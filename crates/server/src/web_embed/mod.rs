use crate::http::error::ApiError;
use crate::http::AppState;
use axum::body::Body;
use axum::extract::State;
use axum::http::{header, Response, StatusCode, Uri};
use axum::response::IntoResponse;
use master_platform_domain::DomainError;
use rust_embed::RustEmbed;

#[derive(RustEmbed)]
#[folder = "$CARGO_MANIFEST_DIR/../../web/dist"]
struct WebAssets;

pub async fn static_or_spa(State(state): State<AppState>, uri: Uri) -> impl IntoResponse {
    let raw_path = uri.path();
    let trimmed = raw_path.trim_start_matches('/');

    // Любой неизвестный /api/* путь обязан возвращать JSON 404 (единый контракт ApiError).
    if trimmed == "api" || trimmed.starts_with("api/") {
        return ApiError(DomainError::NotFound("Маршрут API не найден".into())).into_response();
    }

    // 1. Отдача статических файлов из web/dist (JS/CSS/шрифты/манифест/sw.js)
    if !trimmed.is_empty() {
        if let Some(asset) = WebAssets::get(trimmed) {
            let mime = mime_guess::from_path(trimmed).first_or_octet_stream();
            let cache_control = if trimmed.starts_with("assets/") || trimmed.starts_with("fonts/") {
                "public, max-age=31536000, immutable"
            } else {
                "no-cache"
            };
            return Response::builder()
                .status(StatusCode::OK)
                .header(header::CONTENT_TYPE, mime.as_ref())
                .header(header::CACHE_CONTROL, cache_control)
                .body(Body::from(asset.data))
                .unwrap();
        }
        // Несуществующие статические ассеты возвращают 404, а не HTML SPA.
        if trimmed.starts_with("assets/") || trimmed.starts_with("fonts/") {
            return (StatusCode::NOT_FOUND, "Asset not found").into_response();
        }
    }

    // 2. SPA-страницы (/, /@slug, /app/*) с динамической OpenGraph-подстановкой
    let Some(index_file) = WebAssets::get("index.html") else {
        return (
            StatusCode::SERVICE_UNAVAILABLE,
            "Frontend assets are not bundled",
        )
            .into_response();
    };

    let html = String::from_utf8_lossy(&index_file.data);
    // Кабинеты (/app, /login, /admin) и заглушки /@slug (до E03) закрыты от индексации.
    let robots_noindex = raw_path.starts_with("/@")
        || raw_path == "/login"
        || raw_path == "/app"
        || raw_path.starts_with("/app/")
        || raw_path.starts_with("/admin");
    let rendered = inject_meta(&html, raw_path, &state.public_url, robots_noindex);

    Response::builder()
        .status(StatusCode::OK)
        .header(header::CONTENT_TYPE, "text/html; charset=utf-8")
        .header(header::CACHE_CONTROL, "no-cache")
        .body(Body::from(rendered))
        .unwrap()
}

fn escape_html(raw: &str) -> String {
    raw.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;")
}

pub fn inject_meta(template: &str, path: &str, public_url: &str, robots_noindex: bool) -> String {
    let safe_path = escape_html(path);
    let (title, description) = if let Some(slug) = path.strip_prefix("/@") {
        let clean_slug = escape_html(slug.split('/').next().unwrap_or("master"));
        (
            format!("Витрина @{clean_slug} — Платформа мастеров"),
            format!("Личная витрина мастера @{clean_slug}: изделия, услуги, мастер-классы и прямые заявки без комиссии."),
        )
    } else {
        (
            "Платформа мастеров — личная витрина, QR и CRM без комиссии".to_string(),
            "Бесплатный веб-инструмент для мастеров: мобильная витрина за 3 минуты, размеченные QR-коды, заказы и клиентская база.".to_string(),
        )
    };

    let safe_public_url = escape_html(public_url.trim_end_matches('/'));
    let robots_line = if robots_noindex {
        "\n<meta name=\"robots\" content=\"noindex, nofollow\" />"
    } else {
        ""
    };
    let og_block = format!(
        "<title>{title}</title>\n\
         <meta name=\"description\" content=\"{description}\" />\n\
         <meta property=\"og:type\" content=\"website\" />\n\
         <meta property=\"og:title\" content=\"{title}\" />\n\
         <meta property=\"og:description\" content=\"{description}\" />\n\
         <meta property=\"og:url\" content=\"{safe_public_url}{safe_path}\" />{robots_line}"
    );

    if template.contains("<!--OG_META-->") {
        template.replace("<!--OG_META-->", &og_block)
    } else {
        template.replace("</head>", &format!("{og_block}\n</head>"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn inject_meta_adds_noindex_and_escapes_html() {
        let tpl = "<html><head><!--OG_META--></head><body></body></html>";
        let out = inject_meta(tpl, "/@anna\"<script>", "https://example.test/", true);
        assert!(out.contains("content=\"noindex, nofollow\""));
        assert!(!out.contains("<script>"));
        assert!(out.contains("https://example.test/@anna&quot;&lt;script&gt;"));
    }
}
