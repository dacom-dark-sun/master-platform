use crate::http::AppState;
use axum::body::Body;
use axum::extract::State;
use axum::http::{header, Response, StatusCode, Uri};
use axum::response::IntoResponse;
use rust_embed::RustEmbed;

#[derive(RustEmbed)]
#[folder = "$CARGO_MANIFEST_DIR/../../web/dist"]
struct WebAssets;

pub async fn static_or_spa(State(state): State<AppState>, uri: Uri) -> impl IntoResponse {
    let raw_path = uri.path();
    let trimmed = raw_path.trim_start_matches('/');

    // 1. Отдача статических файлов из web/dist (JS/CSS/шрифты/манифест)
    if !trimmed.is_empty() && !trimmed.starts_with("api/") {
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
    let rendered = inject_meta(&html, raw_path, &state.public_url);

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

fn inject_meta(template: &str, path: &str, public_url: &str) -> String {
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
    let og_block = format!(
        "<title>{title}</title>\n\
         <meta name=\"description\" content=\"{description}\" />\n\
         <meta property=\"og:type\" content=\"website\" />\n\
         <meta property=\"og:title\" content=\"{title}\" />\n\
         <meta property=\"og:description\" content=\"{description}\" />\n\
         <meta property=\"og:url\" content=\"{safe_public_url}{safe_path}\" />"
    );

    if template.contains("<!--OG_META-->") {
        template.replace("<!--OG_META-->", &og_block)
    } else {
        template.replace("</head>", &format!("{og_block}\n</head>"))
    }
}
