use crate::http::error::ApiError;
use axum::extract::{Request, State};
use axum::http::{header, HeaderValue, Method};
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
    auth_max: u32,
    api_max: u32,
    public_max: u32,
    window: Duration,
    auth_buckets: Arc<Mutex<HashMap<IpAddr, (u32, Instant)>>>,
    api_buckets: Arc<Mutex<HashMap<IpAddr, (u32, Instant)>>>,
    public_buckets: Arc<Mutex<HashMap<IpAddr, (u32, Instant)>>>,
}

impl IpRateLimiter {
    pub fn new(auth_max: u32, api_max: u32, public_max: u32, window: Duration) -> Self {
        Self {
            auth_max,
            api_max,
            public_max,
            window,
            auth_buckets: Arc::new(Mutex::new(HashMap::new())),
            api_buckets: Arc::new(Mutex::new(HashMap::new())),
            public_buckets: Arc::new(Mutex::new(HashMap::new())),
        }
    }

    pub fn allow_auth(&self, ip: IpAddr) -> bool {
        Self::check_bucket(&self.auth_buckets, ip, self.auth_max, self.window)
    }

    pub fn allow_api(&self, ip: IpAddr) -> bool {
        Self::check_bucket(&self.api_buckets, ip, self.api_max, self.window)
    }

    pub fn allow_public(&self, ip: IpAddr) -> bool {
        Self::check_bucket(&self.public_buckets, ip, self.public_max, self.window)
    }

    fn check_bucket(
        buckets: &Arc<Mutex<HashMap<IpAddr, (u32, Instant)>>>,
        ip: IpAddr,
        max_requests: u32,
        window: Duration,
    ) -> bool {
        let now = Instant::now();
        let mut map = match buckets.lock() {
            Ok(guard) => guard,
            Err(poisoned) => poisoned.into_inner(),
        };

        if map.len() >= MAX_TRACKED_IPS {
            map.retain(|_, (_, started)| now.duration_since(*started) < window);
            if map.len() >= MAX_TRACKED_IPS {
                let mut oldest: Vec<(IpAddr, Instant)> =
                    map.iter().map(|(k, (_, s))| (*k, *s)).collect();
                oldest.sort_by_key(|(_, s)| *s);
                for (k, _) in oldest.into_iter().take(MAX_TRACKED_IPS / 2) {
                    map.remove(&k);
                }
            }
        }

        let entry = map.entry(ip).or_insert((0, now));
        if now.duration_since(entry.1) >= window {
            *entry = (1, now);
            return true;
        }
        if entry.0 >= max_requests {
            return false;
        }
        entry.0 += 1;
        true
    }
}

/// Извлекает IP клиента строго из заголовка `X-Real-IP`, который безусловно перезаписывает Nginx
/// (`proxy_set_header X-Real-IP $remote_addr;`, сервер слушает только loopback `127.0.0.1:8085`).
/// Клиентский `X-Forwarded-For` намеренно игнорируется для защиты от подмены IP в rate-limit и аудите 152-ФЗ.
pub fn extract_client_ip_str(headers: &axum::http::HeaderMap) -> String {
    if let Some(raw) = headers.get("x-real-ip").and_then(|v| v.to_str().ok()) {
        if let Ok(ip) = raw.trim().parse::<IpAddr>() {
            return ip.to_string();
        }
    }
    Ipv4Addr::LOCALHOST.to_string()
}

fn extract_client_ip(req: &Request) -> IpAddr {
    extract_client_ip_str(req.headers())
        .parse::<IpAddr>()
        .unwrap_or(IpAddr::V4(Ipv4Addr::LOCALHOST))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum RateBucketKind {
    StaticBypass,
    AuthOtpStrict,
    ApiOrMutation,
    PublicPageOrHealth,
}

fn classify_route(path: &str, method: &Method) -> RateBucketKind {
    if path == "/manifest.webmanifest"
        || path == "/sw.js"
        || path == "/icon.svg"
        || path.starts_with("/assets/")
        || path.starts_with("/fonts/")
    {
        return RateBucketKind::StaticBypass;
    }
    if path.starts_with("/api/v1/auth/email/")
        || path == "/api/v1/auth/telegram"
        || path.starts_with("/api/v1/auth/oauth/")
        || path == "/api/v1/auth/sandbox-login"
    {
        return RateBucketKind::AuthOtpStrict;
    }
    if path.starts_with("/api/") || *method != Method::GET {
        return RateBucketKind::ApiOrMutation;
    }
    RateBucketKind::PublicPageOrHealth
}

pub async fn rate_limit_middleware(
    State(limiter): State<IpRateLimiter>,
    req: Request,
    next: Next,
) -> Response {
    let kind = classify_route(req.uri().path(), req.method());
    if kind != RateBucketKind::StaticBypass {
        let ip = extract_client_ip(&req);
        let allowed = match kind {
            RateBucketKind::AuthOtpStrict => limiter.allow_auth(ip),
            RateBucketKind::ApiOrMutation => limiter.allow_api(ip),
            RateBucketKind::PublicPageOrHealth => limiter.allow_public(ip),
            RateBucketKind::StaticBypass => true,
        };
        if !allowed {
            let mut resp = ApiError(DomainError::RateLimited).into_response();
            resp.headers_mut()
                .insert(header::RETRY_AFTER, HeaderValue::from_static("60"));
            return resp;
        }
    }
    next.run(req).await
}

/// Извлекает безопасный origin (`https://host[:port]`) для вставки в Content-Security-Policy.
pub fn extract_csp_origin(raw_url: &str) -> Option<String> {
    let trimmed = raw_url.trim();
    let (scheme, rest) = trimmed
        .strip_prefix("https://")
        .map(|r| ("https://", r))
        .or_else(|| trimmed.strip_prefix("http://").map(|r| ("http://", r)))?;
    let host_port = rest.split('/').next()?.trim();
    if host_port.is_empty()
        || host_port
            .chars()
            .any(|c| c.is_whitespace() || matches!(c, ';' | '\'' | '"' | ','))
    {
        return None;
    }
    Some(format!("{scheme}{host_port}"))
}

/// Строит заголовок Content-Security-Policy с поддержкой внешних origins S3-буфера (Cloudflare R2).
pub fn build_csp_header(extra_origins: &[String]) -> HeaderValue {
    let mut connect_origins = Vec::new();
    for raw in extra_origins {
        if let Some(origin) = extract_csp_origin(raw) {
            if !connect_origins.contains(&origin) {
                connect_origins.push(origin);
            }
        }
    }
    let connect_src = if connect_origins.is_empty() {
        "'self'".to_string()
    } else {
        format!("'self' {}", connect_origins.join(" "))
    };
    let media_src = if connect_origins.is_empty() {
        "'self' blob:".to_string()
    } else {
        format!("'self' blob: {}", connect_origins.join(" "))
    };
    let policy = format!(
        "default-src 'self'; img-src 'self' data: blob: https:; media-src {media_src}; style-src 'self' 'unsafe-inline'; script-src 'self'; font-src 'self' data:; connect-src {connect_src}; frame-ancestors 'none'"
    );
    HeaderValue::from_str(&policy).unwrap_or_else(|_| {
        HeaderValue::from_static(
            "default-src 'self'; img-src 'self' data: blob: https:; style-src 'self' 'unsafe-inline'; script-src 'self'; font-src 'self' data:; connect-src 'self'; frame-ancestors 'none'",
        )
    })
}

pub async fn security_headers_middleware(
    State(csp_header): State<Arc<HeaderValue>>,
    req: Request,
    next: Next,
) -> Response {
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
        (*csp_header).clone(),
    );
    resp
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rate_limiter_separates_auth_api_public_and_static_routes() {
        assert_eq!(
            classify_route("/assets/app.js", &Method::GET),
            RateBucketKind::StaticBypass
        );
        assert_eq!(
            classify_route("/api/v1/auth/email/request-otp", &Method::POST),
            RateBucketKind::AuthOtpStrict
        );
        assert_eq!(
            classify_route("/api/v1/orders", &Method::GET),
            RateBucketKind::ApiOrMutation
        );
        assert_eq!(
            classify_route("/healthz", &Method::GET),
            RateBucketKind::PublicPageOrHealth
        );

        let limiter = IpRateLimiter::new(1, 2, 3, Duration::from_secs(60));
        let ip = IpAddr::V4(Ipv4Addr::new(10, 0, 0, 1));
        assert!(limiter.allow_auth(ip));
        assert!(!limiter.allow_auth(ip));
        assert!(limiter.allow_api(ip));
        assert!(limiter.allow_public(ip));
    }

    #[test]
    fn csp_allows_configured_r2_origin_without_injection() {
        let hv = build_csp_header(&[
            "https://acct123.r2.cloudflarestorage.com/bucket".to_string(),
            "https://media.example.com".to_string(),
            "https://evil.test; script-src *".to_string(),
        ]);
        let s = hv.to_str().unwrap();
        assert!(s.contains(
            "connect-src 'self' https://acct123.r2.cloudflarestorage.com https://media.example.com;"
        ));
        assert!(!s.contains("evil.test"));
    }
}
