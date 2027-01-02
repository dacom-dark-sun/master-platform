use axum::body::Bytes;
use axum::extract::{Path, Query, State};
use axum::http::{header, HeaderMap, StatusCode};
use axum::response::Redirect;
use axum::Json;
use axum_extra::extract::cookie::{Cookie, CookieJar};
use chrono::{DateTime, Utc};
use master_platform_application::social::SocialService;
use master_platform_domain::social::{
    parse_mp4_meta, ConnectSocialAccountInput, CreateSocialPostInput, PresignSocialMediaInput,
    PresignedSocialUpload, SocialAccount, SocialMediaAsset, SocialPlatform, SocialPost,
    SocialPostCursor, SocialPostKind, SocialPostTarget, SocialPostTargetInput,
    UpdateSocialPostInput,
};
use master_platform_domain::DomainError;
use master_platform_infrastructure::auth::OAuthStatePayload;
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use utoipa::ToSchema;
use uuid::Uuid;

use crate::http::error::{ApiError, ApiErrorResponse};
use crate::http::extractors::MasterScope;
use crate::http::AppState;

const SOCIAL_OAUTH_NONCE_COOKIE: &str = "mp_social_oauth_nonce";

fn build_social_oauth_nonce_cookie(nonce: &str, is_https: bool) -> Cookie<'static> {
    let secure = if is_https { "; Secure" } else { "" };
    Cookie::parse(format!(
        "{SOCIAL_OAUTH_NONCE_COOKIE}={nonce}; Path=/api/v1/master/social-accounts/instagram; HttpOnly; SameSite=Lax; Max-Age=900{secure}"
    ))
    .expect("valid social oauth nonce cookie")
    .into_owned()
}

fn clear_social_oauth_nonce_cookie(is_https: bool) -> Cookie<'static> {
    let secure = if is_https { "; Secure" } else { "" };
    Cookie::parse(format!(
        "{SOCIAL_OAUTH_NONCE_COOKIE}=; Path=/api/v1/master/social-accounts/instagram; HttpOnly; SameSite=Lax; Max-Age=0{secure}"
    ))
    .expect("valid clear social oauth nonce cookie")
    .into_owned()
}

fn social_svc(state: &AppState) -> Result<&Arc<SocialService>, ApiError> {
    state.social.as_ref().ok_or_else(|| {
        ApiError(DomainError::ServiceUnavailable(
            "Модуль кросспостинга недоступен без базы данных".into(),
        ))
    })
}

fn encode_social_cursor(c: SocialPostCursor) -> String {
    format!("{}|{}", c.sort_at.timestamp_micros(), c.id)
}

fn decode_social_cursor(raw: Option<&str>) -> Result<Option<SocialPostCursor>, ApiError> {
    let Some(s) = raw.map(str::trim).filter(|s| !s.is_empty()) else {
        return Ok(None);
    };
    let (ts_str, id_str) = s
        .split_once('|')
        .ok_or_else(|| ApiError(DomainError::Validation("Некорректный курсор списка".into())))?;
    let micros = ts_str
        .parse::<i64>()
        .map_err(|_| ApiError(DomainError::Validation("Некорректная метка курсора".into())))?;
    let sort_at = DateTime::<Utc>::from_timestamp_micros(micros)
        .ok_or_else(|| ApiError(DomainError::Validation("Некорректная дата курсора".into())))?;
    let id = Uuid::parse_str(id_str)
        .map_err(|_| ApiError(DomainError::Validation("Некорректный UUID курсора".into())))?;
    Ok(Some(SocialPostCursor { sort_at, id }))
}

#[derive(Debug, Serialize, ToSchema)]
pub struct SocialAccountDto {
    pub id: Uuid,
    pub platform: String,
    pub display_name: String,
    pub external_id: String,
    pub has_secondary_token: bool,
    pub token_expires_at: Option<DateTime<Utc>>,
    pub is_active: bool,
    pub created_at: DateTime<Utc>,
}

impl From<SocialAccount> for SocialAccountDto {
    fn from(a: SocialAccount) -> Self {
        Self {
            id: a.id,
            platform: a.platform.as_str().to_string(),
            display_name: a.display_name,
            external_id: a.external_id,
            has_secondary_token: a.has_secondary_token,
            token_expires_at: a.token_expires_at,
            is_active: a.is_active,
            created_at: a.created_at,
        }
    }
}

#[derive(Debug, Serialize, ToSchema)]
pub struct SocialAccountListResponse {
    pub items: Vec<SocialAccountDto>,
    pub external_s3_configured: bool,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct InstagramOAuthStartResponse {
    pub configured: bool,
    pub state: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub auth_url: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct InstagramOAuthCallbackQuery {
    pub code: String,
    pub state: String,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct ConnectSocialAccountRequest {
    pub platform: String,
    pub display_name: String,
    pub external_id: String,
    #[serde(default)]
    pub access_token: String,
    #[serde(default)]
    pub refresh_token: Option<String>,
    #[serde(default)]
    pub secondary_token: Option<String>,
    #[serde(default)]
    pub token_expires_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct SocialMediaAssetDto {
    pub id: Uuid,
    pub public_url: String,
    pub mime_type: String,
    pub media_kind: String,
    pub size_bytes: i64,
    pub width: Option<i32>,
    pub height: Option<i32>,
    pub duration_sec: Option<i32>,
    pub is_uploaded: bool,
    pub expires_at: DateTime<Utc>,
    pub deleted_at: Option<DateTime<Utc>>,
}

impl From<SocialMediaAsset> for SocialMediaAssetDto {
    fn from(m: SocialMediaAsset) -> Self {
        Self {
            id: m.id,
            public_url: m.public_url,
            mime_type: m.mime_type,
            media_kind: m.media_kind.as_str().to_string(),
            size_bytes: m.size_bytes,
            width: m.width,
            height: m.height,
            duration_sec: m.duration_sec,
            is_uploaded: m.is_uploaded,
            expires_at: m.expires_at,
            deleted_at: m.deleted_at,
        }
    }
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct PresignSocialMediaRequest {
    pub mime_type: String,
    pub size_bytes: i64,
    #[serde(default)]
    pub width: Option<i32>,
    #[serde(default)]
    pub height: Option<i32>,
    #[serde(default)]
    pub duration_sec: Option<i32>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct PresignedSocialUploadResponse {
    pub asset: SocialMediaAssetDto,
    pub upload_url: String,
    pub upload_method: String,
    pub direct_s3: bool,
}

impl From<PresignedSocialUpload> for PresignedSocialUploadResponse {
    fn from(p: PresignedSocialUpload) -> Self {
        Self {
            asset: SocialMediaAssetDto::from(p.asset),
            upload_url: p.upload_url,
            upload_method: p.upload_method,
            direct_s3: p.direct_s3,
        }
    }
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct ConfirmSocialMediaRequest {
    #[serde(default)]
    pub width: Option<i32>,
    #[serde(default)]
    pub height: Option<i32>,
    #[serde(default)]
    pub duration_sec: Option<i32>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct SocialPostTargetRequest {
    pub social_account_id: Uuid,
    pub post_kind: String,
    #[serde(default)]
    pub caption_override: Option<String>,
    #[serde(default)]
    pub story_link_url: Option<String>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct CreateSocialPostRequest {
    pub title: String,
    #[serde(default)]
    pub body: String,
    #[serde(default)]
    pub save_as_draft: bool,
    #[serde(default)]
    pub scheduled_at: Option<DateTime<Utc>>,
    #[serde(default)]
    pub publish_to_clients: bool,
    #[serde(default)]
    pub client_target_qr_id: Option<Uuid>,
    #[serde(default)]
    pub media_ids: Vec<Uuid>,
    #[serde(default)]
    pub targets: Vec<SocialPostTargetRequest>,
    #[serde(default)]
    pub idempotency_key: Option<String>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct UpdateSocialPostRequest {
    #[serde(default)]
    pub title: Option<String>,
    #[serde(default)]
    pub body: Option<String>,
    #[serde(default)]
    pub scheduled_at: Option<DateTime<Utc>>,
    #[serde(default)]
    pub approve_and_schedule: bool,
    #[serde(default)]
    pub media_ids: Option<Vec<Uuid>>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct DuplicateSocialPostRequest {
    #[serde(default = "default_true")]
    pub as_draft: bool,
}

fn default_true() -> bool {
    true
}

#[derive(Debug, Serialize, ToSchema)]
pub struct SocialPostTargetDto {
    pub id: Uuid,
    pub social_account_id: Uuid,
    pub account_display_name: String,
    pub platform: String,
    pub post_kind: String,
    pub caption_override: Option<String>,
    pub story_link_url: Option<String>,
    pub status: String,
    pub external_post_id: Option<String>,
    pub external_url: Option<String>,
    pub error_message: Option<String>,
    pub published_at: Option<DateTime<Utc>>,
}

impl From<SocialPostTarget> for SocialPostTargetDto {
    fn from(t: SocialPostTarget) -> Self {
        Self {
            id: t.id,
            social_account_id: t.social_account_id,
            account_display_name: t.account_display_name,
            platform: t.platform.as_str().to_string(),
            post_kind: t.post_kind.as_str().to_string(),
            caption_override: t.caption_override,
            story_link_url: t.story_link_url,
            status: t.status.as_str().to_string(),
            external_post_id: t.external_post_id,
            external_url: t.external_url,
            error_message: t.error_message,
            published_at: t.published_at,
        }
    }
}

#[derive(Debug, Serialize, ToSchema)]
pub struct SocialPostDto {
    pub id: Uuid,
    pub master_id: Uuid,
    pub title: String,
    pub body: String,
    pub status: String,
    pub scheduled_at: Option<DateTime<Utc>>,
    pub publish_to_clients: bool,
    pub client_target_qr_id: Option<Uuid>,
    pub client_announcement_id: Option<Uuid>,
    pub media: Vec<SocialMediaAssetDto>,
    pub targets: Vec<SocialPostTargetDto>,
    pub created_by_agent: bool,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    pub published_at: Option<DateTime<Utc>>,
}

impl From<SocialPost> for SocialPostDto {
    fn from(p: SocialPost) -> Self {
        Self {
            id: p.id,
            master_id: p.master_id.0,
            title: p.title,
            body: p.body,
            status: p.status.as_str().to_string(),
            scheduled_at: p.scheduled_at,
            publish_to_clients: p.publish_to_clients,
            client_target_qr_id: p.client_target_qr_id,
            client_announcement_id: p.client_announcement_id,
            media: p.media.into_iter().map(SocialMediaAssetDto::from).collect(),
            targets: p.targets.into_iter().map(SocialPostTargetDto::from).collect(),
            created_by_agent: p.created_by_agent,
            created_at: p.created_at,
            updated_at: p.updated_at,
            published_at: p.published_at,
        }
    }
}

#[derive(Debug, Serialize, ToSchema)]
pub struct SocialPostListResponse {
    pub items: Vec<SocialPostDto>,
    pub next_cursor: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct SocialPostListQuery {
    pub from: Option<DateTime<Utc>>,
    pub to: Option<DateTime<Utc>>,
    pub cursor: Option<String>,
    pub limit: Option<i64>,
}

#[utoipa::path(
    get,
    path = "/api/v1/master/social-accounts",
    tag = "social",
    responses(
        (status = 200, description = "Подключённые каналы соцсетей мастера", body = SocialAccountListResponse),
        (status = 403, description = "Нет профиля мастера или недостаточно прав", body = ApiErrorResponse)
    )
)]
pub async fn list_master_social_accounts(
    State(state): State<AppState>,
    scope: MasterScope,
) -> Result<Json<SocialAccountListResponse>, ApiError> {
    scope.require_scope("social:read")?;
    let svc = social_svc(&state)?;
    let items = svc.list_accounts(scope.master_id).await?;
    Ok(Json(SocialAccountListResponse {
        items: items.into_iter().map(SocialAccountDto::from).collect(),
        external_s3_configured: svc.is_external_s3_configured(),
    }))
}

#[utoipa::path(
    post,
    path = "/api/v1/master/social-accounts",
    tag = "social",
    request_body = ConnectSocialAccountRequest,
    responses(
        (status = 201, description = "Канал соцсети подключён (токены зашифрованы AES-256-GCM)", body = SocialAccountDto),
        (status = 403, description = "Доступно только в сессии мастера", body = ApiErrorResponse),
        (status = 422, description = "Ошибка валидации параметров канала", body = ApiErrorResponse)
    )
)]
pub async fn connect_master_social_account(
    State(state): State<AppState>,
    scope: MasterScope,
    Json(req): Json<ConnectSocialAccountRequest>,
) -> Result<(StatusCode, Json<SocialAccountDto>), ApiError> {
    // Подключение и отзыв ключей соцсетей — строго личное действие мастера в сессии.
    scope.require_session_only()?;
    let svc = social_svc(&state)?;
    let platform = SocialPlatform::parse(&req.platform)?;
    let account = svc
        .connect_account(
            scope.master_id,
            ConnectSocialAccountInput {
                platform,
                display_name: req.display_name,
                external_id: req.external_id,
                access_token_plain: req.access_token,
                refresh_token_plain: req.refresh_token,
                secondary_token_plain: req.secondary_token,
                token_expires_at: req.token_expires_at,
            },
        )
        .await?;
    Ok((StatusCode::CREATED, Json(SocialAccountDto::from(account))))
}

#[utoipa::path(
    get,
    path = "/api/v1/master/social-accounts/instagram/oauth-start",
    tag = "social",
    responses(
        (status = 200, description = "Подписанный state и ссылка авторизации Instagram Business OAuth", body = InstagramOAuthStartResponse),
        (status = 403, description = "Доступно только в сессии мастера", body = ApiErrorResponse)
    )
)]
pub async fn instagram_oauth_start(
    State(state): State<AppState>,
    scope: MasterScope,
    jar: CookieJar,
) -> Result<(CookieJar, Json<InstagramOAuthStartResponse>), ApiError> {
    scope.require_session_only()?;
    let svc = social_svc(&state)?;
    let nonce = state.crypto.generate_oauth_nonce();
    let payload = OAuthStatePayload {
        provider: "instagram_social".to_string(),
        nonce: nonce.clone(),
        qr_src: Some(scope.master_id.0.to_string()),
        consent_pdn: true,
        consent_marketing: false,
        issued_at: Utc::now().timestamp(),
    };
    let signed_state = state.crypto.sign_oauth_state(&payload)?;
    let redirect_uri = format!(
        "{}/api/v1/master/social-accounts/instagram/oauth-callback",
        state.public_url.trim_end_matches('/')
    );
    let auth_url = svc.instagram_oauth_start_url(&signed_state, &redirect_uri);
    let configured = auth_url.is_some();
    let is_https = state.public_url.starts_with("https://");
    let jar = jar.add(build_social_oauth_nonce_cookie(&nonce, is_https));
    Ok((
        jar,
        Json(InstagramOAuthStartResponse {
            configured,
            state: signed_state,
            auth_url,
        }),
    ))
}

#[utoipa::path(
    get,
    path = "/api/v1/master/social-accounts/instagram/oauth-callback",
    tag = "social",
    params(
        ("code" = String, Query, description = "Одноразовый код авторизации Instagram"),
        ("state" = String, Query, description = "Подписанный state с одноразовым nonce")
    ),
    responses(
        (status = 303, description = "Перенаправление в раздел каналов после подключения Instagram"),
        (status = 403, description = "Недействительный OAuth state/nonce или чужая сессия", body = ApiErrorResponse)
    )
)]
pub async fn instagram_oauth_callback(
    State(state): State<AppState>,
    scope: MasterScope,
    Query(query): Query<InstagramOAuthCallbackQuery>,
    jar: CookieJar,
) -> Result<(CookieJar, Redirect), ApiError> {
    scope.require_session_only()?;
    let svc = social_svc(&state)?;
    let state_payload = state.crypto.verify_oauth_state(&query.state)?;
    if state_payload.provider != "instagram_social"
        || state_payload.qr_src.as_deref() != Some(&scope.master_id.0.to_string())
    {
        return Err(ApiError(DomainError::Forbidden(
            "OAuth state не соответствует текущей мастерской".into(),
        )));
    }
    let cookie_nonce = jar
        .get(SOCIAL_OAUTH_NONCE_COOKIE)
        .map(|c| c.value().to_string())
        .ok_or_else(|| {
            ApiError(DomainError::Forbidden(
                "Отсутствует cookie подтверждения Instagram OAuth".into(),
            ))
        })?;
    if !state
        .crypto
        .verify_constant_time(&cookie_nonce, &state_payload.nonce)
    {
        return Err(ApiError(DomainError::Forbidden(
            "Недействительный nonce Instagram OAuth".into(),
        )));
    }

    let is_https = state.public_url.starts_with("https://");
    let jar = jar.add(clear_social_oauth_nonce_cookie(is_https));
    let redirect_uri = format!(
        "{}/api/v1/master/social-accounts/instagram/oauth-callback",
        state.public_url.trim_end_matches('/')
    );
    match svc
        .complete_instagram_oauth(scope.master_id, &query.code, &redirect_uri)
        .await
    {
        Ok(_) => Ok((jar, Redirect::to("/app/master/announcements?tab=channels&ig=connected"))),
        Err(_) => Ok((jar, Redirect::to("/app/master/announcements?tab=channels&ig=error"))),
    }
}

#[utoipa::path(
    delete,
    path = "/api/v1/master/social-accounts/{id}",
    tag = "social",
    params(("id" = Uuid, Path, description = "UUID подключённого канала")),
    responses(
        (status = 204, description = "Канал отключён и его токены удалены"),
        (status = 403, description = "Чужой канал или API-токен", body = ApiErrorResponse)
    )
)]
pub async fn delete_master_social_account(
    State(state): State<AppState>,
    scope: MasterScope,
    Path(id): Path<Uuid>,
) -> Result<StatusCode, ApiError> {
    scope.require_session_only()?;
    let svc = social_svc(&state)?;
    svc.delete_account(scope.master_id, id).await?;
    Ok(StatusCode::NO_CONTENT)
}

#[utoipa::path(
    post,
    path = "/api/v1/master/social-media/presign",
    tag = "social",
    request_body = PresignSocialMediaRequest,
    responses(
        (status = 201, description = "Подписанный URL загрузки во временный S3-буфер (TTL 14 дней)", body = PresignedSocialUploadResponse),
        (status = 403, description = "Недостаточно прав", body = ApiErrorResponse),
        (status = 422, description = "Неподдерживаемый MIME или размер > 50 МБ", body = ApiErrorResponse)
    )
)]
pub async fn presign_master_social_media(
    State(state): State<AppState>,
    scope: MasterScope,
    Json(req): Json<PresignSocialMediaRequest>,
) -> Result<(StatusCode, Json<PresignedSocialUploadResponse>), ApiError> {
    if scope.principal.api_token_id.is_some()
        && scope.require_scope("social:write").is_err()
        && scope.require_scope("social:draft").is_err()
    {
        return Err(ApiError(DomainError::Forbidden(
            "Требуется разрешение social:write или social:draft".into(),
        )));
    }
    let svc = social_svc(&state)?;
    let presigned = svc
        .presign_media(
            scope.master_id,
            PresignSocialMediaInput {
                mime_type: req.mime_type,
                size_bytes: req.size_bytes,
                width: req.width,
                height: req.height,
                duration_sec: req.duration_sec,
            },
        )
        .await?;
    Ok((
        StatusCode::CREATED,
        Json(PresignedSocialUploadResponse::from(presigned)),
    ))
}

#[utoipa::path(
    put,
    path = "/api/v1/master/social-media/{id}/upload",
    tag = "social",
    params(("id" = Uuid, Path, description = "UUID медиафайла из presign")),
    request_body(content = Vec<u8>, content_type = "application/octet-stream", description = "Бинарные байты фото или видео"),
    responses(
        (status = 200, description = "Файл сохранён в локальный буфер (fallback без внешнего S3)", body = SocialMediaAssetDto),
        (status = 403, description = "Чужой медиафайл или недостаточно прав", body = ApiErrorResponse)
    )
)]
pub async fn upload_master_social_media_fallback(
    State(state): State<AppState>,
    scope: MasterScope,
    Path(id): Path<Uuid>,
    body: Bytes,
) -> Result<Json<SocialMediaAssetDto>, ApiError> {
    if scope.principal.api_token_id.is_some()
        && scope.require_scope("social:write").is_err()
        && scope.require_scope("social:draft").is_err()
    {
        return Err(ApiError(DomainError::Forbidden(
            "Требуется разрешение social:write или social:draft".into(),
        )));
    }
    let svc = social_svc(&state)?;
    // Для MP4/MOV (ISO BMFF, сигнатура `ftyp`) автоматически извлекаем width/height/duration без ffprobe.
    let meta = if body.len() >= 12 && &body[4..8] == b"ftyp" {
        parse_mp4_meta(&body[..body.len().min(4 * 1024 * 1024)])
    } else {
        master_platform_domain::social::Mp4Meta::default()
    };
    let saved = svc
        .upload_fallback_media(
            scope.master_id,
            id,
            body.to_vec(),
            meta.width,
            meta.height,
            meta.duration_sec,
        )
        .await?;
    Ok(Json(SocialMediaAssetDto::from(saved)))
}

#[utoipa::path(
    get,
    path = "/api/v1/master/social-media/{id}/preview",
    tag = "social",
    params(("id" = Uuid, Path, description = "UUID медиафайла из временного хранилища")),
    responses(
        (status = 307, description = "Временное перенаправление на предпросмотр файла для мастера"),
        (status = 403, description = "Чужой медиафайл или недостаточно прав", body = ApiErrorResponse),
        (status = 404, description = "Временный медиафайл уже удалён после публикации", body = ApiErrorResponse)
    )
)]
pub async fn preview_master_social_media(
    State(state): State<AppState>,
    scope: MasterScope,
    Path(id): Path<Uuid>,
) -> Result<([(header::HeaderName, &'static str); 2], Redirect), ApiError> {
    scope.require_scope("social:read")?;
    let svc = social_svc(&state)?;
    let url = svc.resolve_master_preview_url(scope.master_id, id).await?;
    Ok((
        [
            (header::CACHE_CONTROL, "no-store"),
            (header::REFERRER_POLICY, "no-referrer"),
        ],
        Redirect::temporary(&url),
    ))
}

#[utoipa::path(
    post,
    path = "/api/v1/master/social-media/{id}/confirm",
    tag = "social",
    params(("id" = Uuid, Path, description = "UUID медиафайла после прямой загрузки в S3")),
    request_body = ConfirmSocialMediaRequest,
    responses(
        (status = 200, description = "Загрузка медиафайла подтверждена", body = SocialMediaAssetDto),
        (status = 403, description = "Чужой медиафайл или недостаточно прав", body = ApiErrorResponse)
    )
)]
pub async fn confirm_master_social_media(
    State(state): State<AppState>,
    scope: MasterScope,
    Path(id): Path<Uuid>,
    Json(req): Json<ConfirmSocialMediaRequest>,
) -> Result<Json<SocialMediaAssetDto>, ApiError> {
    if scope.principal.api_token_id.is_some()
        && scope.require_scope("social:write").is_err()
        && scope.require_scope("social:draft").is_err()
    {
        return Err(ApiError(DomainError::Forbidden(
            "Требуется разрешение social:write или social:draft".into(),
        )));
    }
    let svc = social_svc(&state)?;
    let confirmed = svc
        .confirm_media(scope.master_id, id, req.width, req.height, req.duration_sec)
        .await?;
    Ok(Json(SocialMediaAssetDto::from(confirmed)))
}

#[utoipa::path(
    get,
    path = "/api/v1/master/social-posts",
    tag = "social",
    params(
        ("from" = Option<DateTime<Utc>>, Query, description = "Начало периода календаря (RFC 3339)"),
        ("to" = Option<DateTime<Utc>>, Query, description = "Конец периода календаря (RFC 3339)"),
        ("cursor" = Option<String>, Query, description = "Курсор следующей страницы"),
        ("limit" = Option<i64>, Query, description = "Размер страницы (1..50)")
    ),
    responses(
        (status = 200, description = "Календарь и история мультиканальных публикаций мастера", body = SocialPostListResponse),
        (status = 403, description = "Нет профиля мастера или недостаточно прав", body = ApiErrorResponse)
    )
)]
pub async fn list_master_social_posts(
    State(state): State<AppState>,
    scope: MasterScope,
    Query(query): Query<SocialPostListQuery>,
) -> Result<Json<SocialPostListResponse>, ApiError> {
    scope.require_scope("social:read")?;
    let svc = social_svc(&state)?;
    let cursor = decode_social_cursor(query.cursor.as_deref())?;
    let page = svc
        .list_posts(
            scope.master_id,
            query.from,
            query.to,
            cursor,
            query.limit.unwrap_or(30),
        )
        .await?;
    Ok(Json(SocialPostListResponse {
        items: page.items.into_iter().map(SocialPostDto::from).collect(),
        next_cursor: page.next_cursor.map(encode_social_cursor),
    }))
}

#[utoipa::path(
    post,
    path = "/api/v1/master/social-posts",
    tag = "social",
    request_body = CreateSocialPostRequest,
    responses(
        (status = 201, description = "Публикация создана (черновик, запланирована или отправлена в очередь)", body = SocialPostDto),
        (status = 403, description = "Недостаточно прав или чужой канал/медиа", body = ApiErrorResponse),
        (status = 422, description = "Ошибка валидации текста, сроков (> 14 дней) или формата", body = ApiErrorResponse)
    )
)]
pub async fn create_master_social_post(
    State(state): State<AppState>,
    scope: MasterScope,
    headers: HeaderMap,
    Json(req): Json<CreateSocialPostRequest>,
) -> Result<(StatusCode, Json<SocialPostDto>), ApiError> {
    let is_agent = scope.principal.api_token_id.is_some();
    if is_agent {
        if req.save_as_draft {
            if scope.require_scope("social:draft").is_err()
                && scope.require_scope("social:write").is_err()
            {
                return Err(ApiError(DomainError::Forbidden(
                    "Для создания черновиков нужен scope social:draft или social:write".into(),
                )));
            }
        } else {
            scope.require_scope("social:write")?;
            // Массовые рассылки клиентам платформы по API-токену без подтверждения мастера запрещены:
            // агент может запланировать соцсети, а рассылку клиентам — только через черновик на подтверждение мастера.
            if req.publish_to_clients {
                return Err(ApiError(DomainError::Forbidden(
                    "Рассылку клиентам платформы ИИ-агент может создавать только черновиком (save_as_draft=true) на подтверждение мастера".into(),
                )));
            }
        }
    }

    let svc = social_svc(&state)?;
    let mut targets = Vec::with_capacity(req.targets.len());
    for t in req.targets {
        targets.push(SocialPostTargetInput {
            social_account_id: t.social_account_id,
            post_kind: SocialPostKind::parse(&t.post_kind)?,
            caption_override: t.caption_override,
            story_link_url: t.story_link_url,
        });
    }
    let header_key = headers
        .get("Idempotency-Key")
        .and_then(|v| v.to_str().ok())
        .map(ToString::to_string);

    let created = svc
        .create_post(
            scope.master_id,
            CreateSocialPostInput {
                title: req.title,
                body: req.body,
                save_as_draft: req.save_as_draft,
                scheduled_at: req.scheduled_at,
                publish_to_clients: req.publish_to_clients,
                client_target_qr_id: req.client_target_qr_id,
                media_ids: req.media_ids,
                targets,
                created_by_agent: is_agent,
                idempotency_key: req.idempotency_key.or(header_key),
            },
        )
        .await?;
    Ok((StatusCode::CREATED, Json(SocialPostDto::from(created))))
}

#[utoipa::path(
    patch,
    path = "/api/v1/master/social-posts/{id}",
    tag = "social",
    params(("id" = Uuid, Path, description = "UUID публикации")),
    request_body = UpdateSocialPostRequest,
    responses(
        (status = 200, description = "Публикация обновлена, перенесена или подтверждена из черновика", body = SocialPostDto),
        (status = 403, description = "Чужая публикация или недостаточно прав", body = ApiErrorResponse),
        (status = 409, description = "Нельзя редактировать уже опубликованный пост", body = ApiErrorResponse)
    )
)]
pub async fn update_master_social_post(
    State(state): State<AppState>,
    scope: MasterScope,
    Path(id): Path<Uuid>,
    Json(req): Json<UpdateSocialPostRequest>,
) -> Result<Json<SocialPostDto>, ApiError> {
    let is_agent = scope.principal.api_token_id.is_some();
    let mut is_draft_only_agent = false;
    if is_agent {
        let has_write = scope.require_scope("social:write").is_ok();
        let has_draft = scope.require_scope("social:draft").is_ok();
        if req.approve_and_schedule && !has_write {
            return Err(ApiError(DomainError::Forbidden(
                "Для утверждения публикации требуется разрешение social:write".into(),
            )));
        }
        if !has_write && !has_draft {
            return Err(ApiError(DomainError::Forbidden(
                "Требуется разрешение social:write или social:draft".into(),
            )));
        }
        is_draft_only_agent = !has_write;
    }
    let svc = social_svc(&state)?;
    let updated = svc
        .update_post(
            scope.master_id,
            id,
            UpdateSocialPostInput {
                title: req.title,
                body: req.body,
                scheduled_at: req.scheduled_at.map(Some),
                approve_and_schedule: req.approve_and_schedule,
                media_ids: req.media_ids,
                is_agent,
                is_draft_only_agent,
            },
        )
        .await?;
    Ok(Json(SocialPostDto::from(updated)))
}

#[utoipa::path(
    delete,
    path = "/api/v1/master/social-posts/{id}",
    tag = "social",
    params(("id" = Uuid, Path, description = "UUID публикации")),
    responses(
        (status = 200, description = "Публикация отменена, буфер медиа очищен", body = SocialPostDto),
        (status = 403, description = "Чужая публикация или недостаточно прав", body = ApiErrorResponse)
    )
)]
pub async fn cancel_master_social_post(
    State(state): State<AppState>,
    scope: MasterScope,
    Path(id): Path<Uuid>,
) -> Result<Json<SocialPostDto>, ApiError> {
    scope.require_scope("social:write")?;
    let svc = social_svc(&state)?;
    let cancelled = svc.cancel_post(scope.master_id, id).await?;
    Ok(Json(SocialPostDto::from(cancelled)))
}

#[utoipa::path(
    post,
    path = "/api/v1/master/social-posts/{id}/duplicate",
    tag = "social",
    params(("id" = Uuid, Path, description = "UUID исходной публикации")),
    request_body = DuplicateSocialPostRequest,
    responses(
        (status = 201, description = "Копия публикации создана", body = SocialPostDto),
        (status = 403, description = "Чужая публикация или недостаточно прав", body = ApiErrorResponse)
    )
)]
pub async fn duplicate_master_social_post(
    State(state): State<AppState>,
    scope: MasterScope,
    Path(id): Path<Uuid>,
    Json(req): Json<DuplicateSocialPostRequest>,
) -> Result<(StatusCode, Json<SocialPostDto>), ApiError> {
    let is_agent = scope.principal.api_token_id.is_some();
    if is_agent {
        if req.as_draft {
            if scope.require_scope("social:draft").is_err()
                && scope.require_scope("social:write").is_err()
            {
                return Err(ApiError(DomainError::Forbidden(
                    "Требуется разрешение social:draft или social:write".into(),
                )));
            }
        } else {
            scope.require_scope("social:write")?;
        }
    }
    let svc = social_svc(&state)?;
    let dup = svc
        .duplicate_post(scope.master_id, id, req.as_draft, is_agent)
        .await?;
    Ok((StatusCode::CREATED, Json(SocialPostDto::from(dup))))
}

#[utoipa::path(
    post,
    path = "/api/v1/master/social-posts/{id}/retry",
    tag = "social",
    params(("id" = Uuid, Path, description = "UUID публикации")),
    responses(
        (status = 200, description = "Неудачные каналы повторно поставлены в очередь", body = SocialPostDto),
        (status = 403, description = "Чужая публикация или недостаточно прав", body = ApiErrorResponse)
    )
)]
pub async fn retry_master_social_post(
    State(state): State<AppState>,
    scope: MasterScope,
    Path(id): Path<Uuid>,
) -> Result<Json<SocialPostDto>, ApiError> {
    scope.require_scope("social:write")?;
    let svc = social_svc(&state)?;
    let retried = svc.retry_failed_targets(scope.master_id, id).await?;
    Ok(Json(SocialPostDto::from(retried)))
}
