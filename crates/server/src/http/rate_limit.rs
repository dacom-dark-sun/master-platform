use crate::http::error::ApiError;
use axum::extract::{Request, State};
use axum::http::{header, HeaderValue};
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};
use master_platform_domain::DomainError;
use std::collections::HashMap;
use std::net::{IpAddr, Ipv4Addr};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const MAX_TRACKED_IPS: usize = 20_000;

#[derive(Clone)]
pub struct IpRateLimiter {
    max_requests: u32,
    window: Duration,
    buckets: Arc<Mutex<HashMap<IpAddr, (u32, Instant)>>>,
}

impl IpRateLimiter {
    pub fn new(max_requests: u32, window: Duration) -> Self {
        Self {
            max_requests,
            window,
            buckets: Arc::new(Mutex::new(HashMap::new())),
        }
    }

    pub fn allow(&self, ip: IpAddr) -> bool {
        let now = Instant::now();
        let Ok(mut map) = self.buckets.lock() else {
            return true;
        };

        // Жёсткий верхний предел карты IP: при переполнении удаляем просроченные, затем старейшую половину.
        if map.len() >= MAX_TRACKED_IPS {
            map.retain(|_, (_, started)| now.duration_since(*started) < self.window);
            if map.len() >= MAX_TRACKED_IPS {
                let mut oldest: Vec<(IpAddr, Instant)> =
                    map.iter().map(|(ip, (_, s))| (*ip, *s)).collect();
                oldest.sort_by_key(|(_, s)| *s);
                for (ip, _) in oldest.into_iter().take(MAX_TRACKED_IPS / 2) {
                    map.remove(&ip);
                }
            }
        }

        let entry = map.entry(ip).or_insert((0, now));
        if now.duration_since(entry.1) >= self.window {
            *entry = (1, now);
            return true;
        }
        if entry.0 >= self.max_requests {
            return false;
        }
        entry.0 += 1;
        true
    }
}

fn extract_client_ip(req: &Request) -> IpAddr {
    if let Some(raw) = req
        .headers()
        .get("x-real-ip")
        .or_else(|| req.headers().get("x-forwarded-for"))
        .and_then(|v| v.to_str().ok())
    {
        if let Some(first) = raw.split(',').next() {
            if let Ok(ip) = first.trim().parse::<IpAddr>() {
                return ip;
            }
        }
    }
    IpAddr::V4(Ipv4Addr::LOCALHOST)
}

fn is_rate_limited_route(path: &str, method: &axum::http::Method) -> bool {
    // Статика, шрифты, PWA-файлы и служебные пробы не расходуют квоту (защита от CGNAT на ярмарках).
    if path == "/healthz"
        || path == "/metrics"
        || path == "/manifest.webmanifest"
        || path == "/sw.js"
        || path == "/icon.svg"
        || path.starts_with("/assets/")
        || path.starts_with("/fonts/")
    {
        return false;
    }
    // Ограничиваем все API-маршруты и любые мутирующие запросы.
    path.starts_with("/api/") || *method != axum::http::Method::GET
}

pub async fn rate_limit_middleware(
    State(limiter): State<IpRateLimiter>,
    req: Request,
    next: Next,
) -> Response {
    if !is_rate_limited_route(req.uri().path(), req.method()) {
        return next.run(req).await;
    }
    let ip = extract_client_ip(&req);
    if !limiter.allow(ip) {
        let mut resp = ApiError(DomainError::RateLimited).into_response();
        resp.headers_mut()
            .insert(header::RETRY_AFTER, HeaderValue::from_static("60"));
        return resp;
    }
    next.run(req).await
}

pub async fn security_headers_middleware(req: Request, next: Next) -> Response {
    let mut resp = next.run(req).await;
    let headers = resp.headers_mut();
    headers.insert(
        header::X_CONTENT_TYPE_OPTIONS,
        HeaderValue::from_static("nosniff"),
    );
    headers.insert(header::X_FRAME_OPTIONS, HeaderValue::from_static("DENY"));
    headers.insert(
        header::REFERRER_POLICY,
        HeaderValue::from_static("strict-origin-when-cross-origin"),
    );
    headers.insert(
        header::HeaderName::from_static("permissions-policy"),
        HeaderValue::from_static("camera=(), microphone=(), geolocation=()"),
    );
    headers.insert(
        header::STRICT_TRANSPORT_SECURITY,
        HeaderValue::from_static("max-age=31536000; includeSubDomains"),
    );
    headers.insert(
        header::CONTENT_SECURITY_POLICY,
        HeaderValue::from_static(
            "default-src 'self'; img-src 'self' data: https:; style-src 'self' 'unsafe-inline'; script-src 'self'; font-src 'self' data:; connect-src 'self'; frame-ancestors 'none'",
        ),
    );
    resp
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rate_limiter_allows_within_quota_and_blocks_excess() {
        let limiter = IpRateLimiter::new(2, Duration::from_secs(60));
        let ip = IpAddr::V4(Ipv4Addr::new(10, 0, 0, 1));
        assert!(limiter.allow(ip));
        assert!(limiter.allow(ip));
        assert!(!limiter.allow(ip));

        let other = IpAddr::V4(Ipv4Addr::new(10, 0, 0, 2));
        assert!(limiter.allow(other));
    }
}
