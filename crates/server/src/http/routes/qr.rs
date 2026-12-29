use crate::http::error::{ApiError, ApiErrorResponse};
use crate::http::extractors::MasterScope;
use crate::http::AppState;
use axum::body::Body;
use axum::extract::{Path, Query, State};
use axum::http::{header, Response, StatusCode};
use axum::response::Redirect;
use axum::Json;
use axum_extra::extract::cookie::{Cookie, CookieJar};
use chrono::{DateTime, Utc};
use master_platform_domain::qr::{CreateQrInput, QrCodeRecord, QrDownloadFormat};
use master_platform_domain::DomainError;
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use utoipa::ToSchema;
use uuid::Uuid;

pub const QR_SOURCE_COOKIE_NAME: &str = "mp_qr_src";

#[derive(Debug, Serialize, ToSchema)]
pub struct QrCodeDto {
    pub id: Uuid,
    pub master_id: Uuid,
    pub code: String,
    pub label: String,
    pub welcome_bonus_points: i32,
    pub is_pinned: bool,
    pub scans_count: i64,
    pub clients_count: i64,
    pub orders_count: i64,
    pub short_url: String,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

impl QrCodeDto {
    pub fn from_record(r: &QrCodeRecord, public_url: &str) -> Self {
        Self {
            id: r.id,
            master_id: r.master_id.0,
            code: r.code.clone(),
            label: r.label.clone(),
            welcome_bonus_points: r.welcome_bonus_points,
            is_pinned: r.is_pinned,
            scans_count: r.scans_count,
            clients_count: r.clients_count,
            orders_count: r.orders_count,
            short_url: format!("{}/q/{}", public_url.trim_end_matches('/'), r.code),
            created_at: r.created_at,
            updated_at: r.updated_at,
        }
    }
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct CreateQrRequest {
    #[serde(default)]
    pub code: Option<String>,
    pub label: String,
    #[serde(default)]
    pub welcome_bonus_points: i32,
    #[serde(default)]
    pub is_pinned: bool,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct QrDownloadQuery {
    #[serde(default = "default_svg")]
    pub format: String,
}

fn default_svg() -> String {
    "svg".to_string()
}

fn require_qr(
    state: &AppState,
) -> Result<&Arc<master_platform_application::qr::QrService>, ApiError> {
    state.qr.as_ref().ok_or_else(|| {
        ApiError(DomainError::ServiceUnavailable(
            "Модуль QR-кодов недоступен без базы данных".into(),
        ))
    })
}

fn build_qr_source_cookie(code: &str, is_https: bool) -> Cookie<'static> {
    let secure = if is_https { "; Secure" } else { "" };
    // Бессрочная first-party метка источника (10 лет, без искусственного срока сброса).
    Cookie::parse(format!(
        "{QR_SOURCE_COOKIE_NAME}={code}; Path=/; SameSite=Lax; Max-Age=315360000{secure}"
    ))
    .expect("valid qr source cookie")
    .into_owned()
}

#[utoipa::path(
    get,
    path = "/api/v1/master/qr-codes",
    tag = "qr",
    responses(
        (status = 200, description = "Список размеченных QR-кодов мастера", body = Vec<QrCodeDto>),
        (status = 403, description = "Профиль мастера не настроен", body = ApiErrorResponse)
    )
)]
pub async fn list_master_qr_codes(
    State(state): State<AppState>,
    scope: MasterScope,
) -> Result<Json<Vec<QrCodeDto>>, ApiError> {
    scope.require_scope("qr:read")?;
    let svc = require_qr(&state)?;
    let rows = svc.list_my_qrs(scope.master_id).await?;
    Ok(Json(
        rows.iter()
            .map(|r| QrCodeDto::from_record(r, &state.public_url))
            .collect(),
    ))
}

#[utoipa::path(
    post,
    path = "/api/v1/master/qr-codes",
    tag = "qr",
    request_body = CreateQrRequest,
    responses(
        (status = 201, description = "Размеченный QR-код создан", body = QrCodeDto),
        (status = 409, description = "Код QR уже занят", body = ApiErrorResponse),
        (status = 422, description = "Ошибка валидации параметров QR", body = ApiErrorResponse)
    )
)]
pub async fn create_master_qr_code(
    State(state): State<AppState>,
    scope: MasterScope,
    Json(req): Json<CreateQrRequest>,
) -> Result<(StatusCode, Json<QrCodeDto>), ApiError> {
    scope.require_scope("qr:write")?;
    let svc = require_qr(&state)?;
    let created = svc
        .create_qr(
            scope.master_id,
            CreateQrInput {
                code: req.code,
                label: req.label,
                welcome_bonus_points: req.welcome_bonus_points,
                is_pinned: req.is_pinned,
            },
        )
        .await?;
    Ok((
        StatusCode::CREATED,
        Json(QrCodeDto::from_record(&created, &state.public_url)),
    ))
}

#[utoipa::path(
    post,
    path = "/api/v1/master/qr-codes/{id}/pin",
    tag = "qr",
    params(
        ("id" = Uuid, Path, description = "Идентификатор QR-кода")
    ),
    responses(
        (status = 200, description = "QR-код закреплён как активный", body = QrCodeDto),
        (status = 403, description = "Нет доступа к чужому QR-коду", body = ApiErrorResponse),
        (status = 404, description = "QR-код не найден", body = ApiErrorResponse)
    )
)]
pub async fn pin_master_qr_code(
    State(state): State<AppState>,
    scope: MasterScope,
    Path(id): Path<Uuid>,
) -> Result<Json<QrCodeDto>, ApiError> {
    scope.require_scope("qr:write")?;
    let svc = require_qr(&state)?;
    let pinned = svc.pin_qr(scope.master_id, id).await?;
    Ok(Json(QrCodeDto::from_record(&pinned, &state.public_url)))
}

#[utoipa::path(
    delete,
    path = "/api/v1/master/qr-codes/{id}",
    tag = "qr",
    params(
        ("id" = Uuid, Path, description = "Идентификатор QR-кода")
    ),
    responses(
        (status = 204, description = "QR-код удалён"),
        (status = 403, description = "Нет доступа к чужому QR-коду", body = ApiErrorResponse),
        (status = 404, description = "QR-код не найден", body = ApiErrorResponse)
    )
)]
pub async fn delete_master_qr_code(
    State(state): State<AppState>,
    scope: MasterScope,
    Path(id): Path<Uuid>,
) -> Result<StatusCode, ApiError> {
    scope.require_scope("qr:write")?;
    let svc = require_qr(&state)?;
    svc.delete_qr(scope.master_id, id).await?;
    Ok(StatusCode::NO_CONTENT)
}

#[utoipa::path(
    get,
    path = "/api/v1/master/qr-codes/{id}/download",
    tag = "qr",
    params(
        ("id" = Uuid, Path, description = "Идентификатор QR-кода"),
        ("format" = Option<String>, Query, description = "Формат макета: svg, png или pdf")
    ),
    responses(
        (status = 200, description = "Готовый макет QR-кода (SVG, PNG или векторный PDF)"),
        (status = 403, description = "Нет доступа к чужому QR-коду", body = ApiErrorResponse),
        (status = 404, description = "QR-код не найден", body = ApiErrorResponse)
    )
)]
pub async fn download_master_qr_code(
    State(state): State<AppState>,
    scope: MasterScope,
    Path(id): Path<Uuid>,
    Query(query): Query<QrDownloadQuery>,
) -> Result<Response<Body>, ApiError> {
    scope.require_scope("qr:read")?;
    let svc = require_qr(&state)?;
    let fmt = QrDownloadFormat::parse(&query.format)?;
    let (code, asset) = svc
        .render_qr_download(scope.master_id, id, fmt, &state.public_url)
        .await?;

    let disposition = format!(
        "inline; filename=\"qr-{}.{}\"",
        code, asset.extension
    );
    Ok(Response::builder()
        .status(StatusCode::OK)
        .header(header::CONTENT_TYPE, asset.content_type)
        .header(header::CONTENT_DISPOSITION, disposition)
        .header(header::CACHE_CONTROL, "no-store")
        .header(header::X_CONTENT_TYPE_OPTIONS, "nosniff")
        .body(Body::from(asset.bytes))
        .unwrap())
}

/// Публичный короткий переход по QR-коду (`/q/{code}`):
/// увеличивает счётчик сканирований, сохраняет бессрочную cookie `mp_qr_src` и переводит на `/@{slug}?qr_src={code}`.
pub async fn redirect_qr_scan(
    State(state): State<AppState>,
    Path(code): Path<String>,
    jar: CookieJar,
) -> Result<(CookieJar, Redirect), ApiError> {
    let svc = require_qr(&state)?;
    let Some(target) = svc.resolve_and_record_scan(&code).await? else {
        return Ok((jar, Redirect::temporary("/")));
    };

    let is_https = state.public_url.starts_with("https://");
    let jar = jar.add(build_qr_source_cookie(&target.code, is_https));
    let dest = format!("/@{}?qr_src={}", target.master_slug.as_str(), target.code);
    Ok((jar, Redirect::temporary(&dest)))
}
