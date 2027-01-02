use crate::http::error::ApiError;
use crate::http::routes::showcase::PublicStorefrontDto;
use crate::http::AppState;
use axum::body::Body;
use axum::extract::State;
use axum::http::{header, Response, StatusCode, Uri};
use axum::response::IntoResponse;
use master_platform_domain::{DomainError, Slug};
use rust_embed::RustEmbed;

#[derive(RustEmbed)]
#[folder = "$CARGO_MANIFEST_DIR/../../web/dist"]
struct WebAssets;

pub struct MetaContext {
    pub title: String,
    pub description: String,
    pub og_image: Option<String>,
    pub robots_noindex: bool,
    pub initial_state_json: Option<String>,
}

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
        if trimmed.starts_with("assets/") || trimmed.starts_with("fonts/") {
            return (StatusCode::NOT_FOUND, "Asset not found").into_response();
        }
    }

    // 2. SPA-страницы (/, /@slug, /app/*) с динамической серверной OpenGraph-подстановкой и JSON initial state
    let Some(index_file) = WebAssets::get("index.html") else {
        return (
            StatusCode::SERVICE_UNAVAILABLE,
            "Frontend assets are not bundled",
        )
            .into_response();
    };

    let html = String::from_utf8_lossy(&index_file.data);
    let meta = resolve_meta(&state, raw_path).await;
    let rendered = inject_meta(&html, raw_path, &state.public_url, &meta);

    Response::builder()
        .status(StatusCode::OK)
        .header(header::CONTENT_TYPE, "text/html; charset=utf-8")
        .header(header::CACHE_CONTROL, "no-cache")
        .body(Body::from(rendered))
        .unwrap()
}

async fn resolve_meta(state: &AppState, raw_path: &str) -> MetaContext {
    if let Some(slug_part) = raw_path.strip_prefix("/@") {
        let slug_candidate = slug_part.split('/').next().unwrap_or("");
        if let (Ok(slug), Some(showcase)) = (Slug::parse(slug_candidate), &state.showcase) {
            if let Ok(Some(storefront)) = showcase.get_public_storefront(&slug).await {
                let dto = PublicStorefrontDto::from(&storefront);
                let title = if storefront.master.specialty.is_empty() {
                    format!("{} — Платформа мастеров", storefront.master.display_name)
                } else {
                    format!(
                        "{} · {} — Платформа мастеров",
                        storefront.master.display_name, storefront.master.specialty
                    )
                };
                let description = if !storefront.master.bio.is_empty() {
                    storefront.master.bio.chars().take(180).collect()
                } else {
                    format!(
                        "Личная витрина мастера {}: изделия, услуги, мастер-классы и прямые заявки без комиссии.",
                        storefront.master.display_name
                    )
                };
                let og_image = storefront
                    .master
                    .avatar_url
                    .clone()
                    .or_else(|| {
                        storefront
                            .items
                            .iter()
                            .find_map(|i| i.photos.first().cloned())
                    })
                    .map(|url| {
                        if url.starts_with('/') {
                            format!("{}{url}", state.public_url.trim_end_matches('/'))
                        } else {
                            url
                        }
                    });
                let initial_state_json = serde_json::to_string(&dto).ok();
                return MetaContext {
                    title,
                    description,
                    og_image,
                    robots_noindex: !storefront.master.is_indexed,
                    initial_state_json,
                };
            }
        }
        return MetaContext {
            title: format!("Витрина @{slug_candidate} — Платформа мастеров"),
            description: format!(
                "Личная витрина мастера @{slug_candidate}: изделия, услуги, мастер-классы и прямые заявки без комиссии."
            ),
            og_image: None,
            robots_noindex: true,
            initial_state_json: None,
        };
    }

    let is_private_route = raw_path == "/"
        || raw_path == "/login"
        || raw_path == "/app"
        || raw_path.starts_with("/app/")
        || raw_path.starts_with("/admin");

    let title = if raw_path == "/" || raw_path == "/login" {
        "Вход — Платформа мастеров"
    } else {
        "Платформа мастеров"
    };

    MetaContext {
        title: title.to_string(),
        description: "Единый аккаунт для вашей витрины мастера и заказов у других мастеров.".to_string(),
        og_image: None,
        robots_noindex: is_private_route,
        initial_state_json: None,
    }
}

fn escape_html(raw: &str) -> String {
    raw.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;")
}

fn escape_json_for_script(raw_json: &str) -> String {
    raw_json
        .replace('&', "\\u0026")
        .replace('<', "\\u003c")
        .replace('>', "\\u003e")
        .replace('\u{2028}', "\\u2028")
        .replace('\u{2029}', "\\u2029")
}

pub fn inject_meta(template: &str, path: &str, public_url: &str, meta: &MetaContext) -> String {
    let safe_path = escape_html(path);
    let safe_title = escape_html(&meta.title);
    let safe_desc = escape_html(&meta.description);
    let safe_public_url = escape_html(public_url.trim_end_matches('/'));

    let robots_line = if meta.robots_noindex {
        "\n<meta name=\"robots\" content=\"noindex, nofollow\" />"
    } else {
        ""
    };
    let og_image_line = match &meta.og_image {
        Some(img) => format!("\n<meta property=\"og:image\" content=\"{}\" />", escape_html(img)),
        None => String::new(),
    };
    // JSON-данные передаются через неисполняемый application/json тег, совместимый со строгим CSP script-src 'self'.
    let state_script = match &meta.initial_state_json {
        Some(json) => format!(
            "\n<script id=\"mp-initial-state\" type=\"application/json\">{}</script>",
            escape_json_for_script(json)
        ),
        None => String::new(),
    };

    let og_block = format!(
        "<title>{safe_title}</title>\n\
         <meta name=\"description\" content=\"{safe_desc}\" />\n\
         <meta property=\"og:type\" content=\"website\" />\n\
         <meta property=\"og:title\" content=\"{safe_title}\" />\n\
         <meta property=\"og:description\" content=\"{safe_desc}\" />\n\
         <meta property=\"og:url\" content=\"{safe_public_url}{safe_path}\" />{og_image_line}{robots_line}{state_script}"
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
    fn inject_meta_adds_noindex_and_escapes_html_and_json() {
        let tpl = "<html><head><!--OG_META--></head><body></body></html>";
        let meta = MetaContext {
            title: "Анна <script>".into(),
            description: "Керамика".into(),
            og_image: Some("https://cdn.test/a.webp".into()),
            robots_noindex: true,
            initial_state_json: Some("{\"bio\":\"</script><img onerror=1>\"}".into()),
        };
        let out = inject_meta(tpl, "/@anna\"<script>", "https://example.test/", &meta);
        assert!(out.contains("content=\"noindex, nofollow\""));
        assert!(!out.contains("<script>"));
        assert!(!out.contains("</script><img"));
        assert!(out.contains("id=\"mp-initial-state\" type=\"application/json\""));
        assert!(out.contains("https://example.test/@anna&quot;&lt;script&gt;"));
    }
}
