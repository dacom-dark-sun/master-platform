use crate::http::error::{ApiError, ApiErrorResponse};
use crate::http::extractors::{AuthUser, MasterScope};
use crate::http::AppState;
use axum::extract::{Path, Query, State};
use axum::http::{header, HeaderMap, StatusCode};
use axum::response::{Html, IntoResponse, Response};
use axum::Json;
use chrono::{DateTime, Utc};
use master_platform_domain::messaging::{
    Announcement, AnnouncementCursor, AnnouncementQuota, BindChannelStart, ChannelType,
    ClientAnnouncementItem, CreateAnnouncementInput, NotificationChannelState,
    WebPushSubscriptionInput,
};
use master_platform_domain::{DomainError, MasterId};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;
use uuid::Uuid;

#[derive(Debug, Serialize, ToSchema)]
pub struct NotificationChannelDto {
    pub channel_type: String,
    pub is_connected: bool,
    pub is_enabled: bool,
    pub verified_at: Option<DateTime<Utc>>,
    pub updated_at: Option<DateTime<Utc>>,
}

impl From<NotificationChannelState> for NotificationChannelDto {
    fn from(s: NotificationChannelState) -> Self {
        Self {
            channel_type: s.channel_type.as_str().to_string(),
            is_connected: s.is_connected,
            is_enabled: s.is_enabled,
            verified_at: s.verified_at,
            updated_at: s.updated_at,
        }
    }
}

#[derive(Debug, Serialize, ToSchema)]
pub struct NotificationChannelsResponse {
    pub channels: Vec<NotificationChannelDto>,
    pub vapid_public_key: Option<String>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct StartBindChannelResponse {
    pub channel_type: String,
    pub deep_link: String,
    pub bot_handle: String,
    pub expires_at: DateTime<Utc>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sandbox_token: Option<String>,
}

impl From<BindChannelStart> for StartBindChannelResponse {
    fn from(b: BindChannelStart) -> Self {
        Self {
            channel_type: b.channel_type.as_str().to_string(),
            deep_link: b.deep_link,
            bot_handle: b.bot_handle,
            expires_at: b.expires_at,
            sandbox_token: b.sandbox_token,
        }
    }
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct ToggleChannelRequest {
    pub is_enabled: bool,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct WebPushSubscribeRequest {
    pub endpoint: String,
    pub p256dh: String,
    pub auth: String,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct AnnouncementQuotaDto {
    pub used_this_week: i32,
    pub weekly_limit: i32,
    pub remaining_this_week: i32,
}

impl From<AnnouncementQuota> for AnnouncementQuotaDto {
    fn from(q: AnnouncementQuota) -> Self {
        Self {
            used_this_week: q.used_this_week,
            weekly_limit: q.weekly_limit,
            remaining_this_week: q.remaining_this_week,
        }
    }
}

#[derive(Debug, Serialize, ToSchema)]
pub struct AnnouncementDto {
    pub id: Uuid,
    pub master_id: Uuid,
    pub title: String,
    pub body: String,
    pub target_qr_id: Option<Uuid>,
    pub target_qr_label: Option<String>,
    pub recipients_count: i32,
    pub delivered_count: i32,
    pub created_at: DateTime<Utc>,
}

impl From<Announcement> for AnnouncementDto {
    fn from(a: Announcement) -> Self {
        Self {
            id: a.id,
            master_id: a.master_id.0,
            title: a.title,
            body: a.body,
            target_qr_id: a.target_qr_id,
            target_qr_label: a.target_qr_label,
            recipients_count: a.recipients_count,
            delivered_count: a.delivered_count,
            created_at: a.created_at,
        }
    }
}

#[derive(Debug, Serialize, ToSchema)]
pub struct MasterAnnouncementListResponse {
    pub items: Vec<AnnouncementDto>,
    pub next_cursor: Option<String>,
    pub quota: AnnouncementQuotaDto,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct ClientAnnouncementDto {
    pub id: Uuid,
    pub master_id: Uuid,
    pub master_slug: String,
    pub master_name: String,
    pub title: String,
    pub body: String,
    pub created_at: DateTime<Utc>,
}

impl From<ClientAnnouncementItem> for ClientAnnouncementDto {
    fn from(a: ClientAnnouncementItem) -> Self {
        Self {
            id: a.id,
            master_id: a.master_id.0,
            master_slug: a.master_slug,
            master_name: a.master_name,
            title: a.title,
            body: a.body,
            created_at: a.created_at,
        }
    }
}

#[derive(Debug, Serialize, ToSchema)]
pub struct ClientAnnouncementListResponse {
    pub items: Vec<ClientAnnouncementDto>,
    pub next_cursor: Option<String>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct CreateAnnouncementRequest {
    pub title: String,
    pub body: String,
    pub target_qr_id: Option<Uuid>,
    pub idempotency_key: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct AnnouncementListQuery {
    pub cursor: Option<String>,
    pub limit: Option<i64>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct BotWebhookResponse {
    pub ok: bool,
    pub bound: bool,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct TelegramWebhookUpdate {
    pub message: Option<TelegramWebhookMessage>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct TelegramWebhookMessage {
    pub chat: TelegramWebhookChat,
    pub text: Option<String>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct TelegramWebhookChat {
    pub id: i64,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct VkWebhookUpdate {
    #[serde(rename = "type")]
    pub event_type: Option<String>,
    pub secret: Option<String>,
    pub object: Option<VkWebhookObject>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct VkWebhookObject {
    pub message: Option<VkWebhookMessage>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct VkWebhookMessage {
    pub peer_id: Option<i64>,
    pub from_id: Option<i64>,
    pub text: Option<String>,
    #[serde(rename = "ref")]
    pub ref_param: Option<String>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct MaxWebhookUpdate {
    pub chat_id: Option<String>,
    pub text: Option<String>,
    pub payload: Option<String>,
}

fn messaging_svc(
    state: &AppState,
) -> Result<&std::sync::Arc<master_platform_application::messaging::MessagingService>, ApiError> {
    state.messaging.as_ref().ok_or_else(|| {
        ApiError(DomainError::ServiceUnavailable(
            "Сервис уведомлений и анонсов недоступен без базы данных".into(),
        ))
    })
}

fn encode_cursor(c: AnnouncementCursor) -> String {
    format!("{}|{}", c.created_at.timestamp_micros(), c.id)
}

fn decode_cursor(raw: Option<&str>) -> Result<Option<AnnouncementCursor>, ApiError> {
    let Some(s) = raw.map(str::trim).filter(|v| !v.is_empty()) else {
        return Ok(None);
    };
    let (ts_raw, id_raw) = s
        .split_once('|')
        .ok_or_else(|| ApiError(DomainError::Validation("Некорректный курсор списка".into())))?;
    let micros: i64 = ts_raw
        .parse()
        .map_err(|_| ApiError(DomainError::Validation("Некорректный курсор списка".into())))?;
    let created_at = DateTime::<Utc>::from_timestamp_micros(micros)
        .ok_or_else(|| ApiError(DomainError::Validation("Некорректный курсор списка".into())))?;
    let id = Uuid::parse_str(id_raw)
        .map_err(|_| ApiError(DomainError::Validation("Некорректный курсор списка".into())))?;
    Ok(Some(AnnouncementCursor { created_at, id }))
}

fn extract_start_token(text: Option<&str>) -> Option<&str> {
    let t = text?.trim();
    if let Some(rest) = t.strip_prefix("/start") {
        let tok = rest.trim();
        if !tok.is_empty() {
            return Some(tok.split_whitespace().next().unwrap_or(tok));
        }
    }
    if let Some(rest) = t.strip_prefix("start ") {
        let tok = rest.trim();
        if !tok.is_empty() {
            return Some(tok.split_whitespace().next().unwrap_or(tok));
        }
    }
    None
}

fn verify_webhook_secret(
    state: &AppState,
    configured: Option<&str>,
    sandbox_default: &str,
    provided: Option<&str>,
) -> Result<(), ApiError> {
    let expected = match configured.map(str::trim).filter(|s| !s.is_empty()) {
        Some(secret) => secret,
        None if state.dev_sandbox => sandbox_default,
        None => {
            return Err(ApiError(DomainError::ServiceUnavailable(
                "Вебхук бота не настроен на сервере".into(),
            )));
        }
    };
    let Some(got) = provided.map(str::trim).filter(|s| !s.is_empty()) else {
        return Err(ApiError(DomainError::Forbidden(
            "Отсутствует подпись вебхука".into(),
        )));
    };
    if !state.crypto.verify_constant_time(expected, got) {
        return Err(ApiError(DomainError::Forbidden(
            "Неверный секрет вебхука".into(),
        )));
    }
    Ok(())
}

#[utoipa::path(
    get,
    path = "/api/v1/notifications/channels",
    tag = "messaging",
    responses(
        (status = 200, description = "Состояние каналов уведомлений пользователя", body = NotificationChannelsResponse),
        (status = 401, description = "Не авторизован", body = ApiErrorResponse)
    )
)]
pub async fn list_notification_channels(
    State(state): State<AppState>,
    auth: AuthUser,
) -> Result<Json<NotificationChannelsResponse>, ApiError> {
    auth.require_session_only()?;
    let svc = messaging_svc(&state)?;
    let channels = svc.list_channels(auth.0.user.id).await?;
    Ok(Json(NotificationChannelsResponse {
        channels: channels.into_iter().map(NotificationChannelDto::from).collect(),
        vapid_public_key: state.vapid_public_key.clone(),
    }))
}

#[utoipa::path(
    post,
    path = "/api/v1/notifications/channels/{channel}/start-bind",
    tag = "messaging",
    params(("channel" = String, Path, description = "Канал: telegram | vk | max")),
    responses(
        (status = 200, description = "Ссылка подключения бота", body = StartBindChannelResponse),
        (status = 400, description = "Некорректный канал", body = ApiErrorResponse)
    )
)]
pub async fn start_bind_notification_channel(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(channel): Path<String>,
) -> Result<Json<StartBindChannelResponse>, ApiError> {
    auth.require_session_only()?;
    let svc = messaging_svc(&state)?;
    let ch = ChannelType::parse(&channel)?;
    let started = svc.start_bot_bind(auth.0.user.id, ch).await?;
    Ok(Json(StartBindChannelResponse::from(started)))
}

#[utoipa::path(
    post,
    path = "/api/v1/notifications/channels/{channel}/toggle",
    tag = "messaging",
    params(("channel" = String, Path, description = "Канал: email | telegram | vk | max | web_push")),
    request_body = ToggleChannelRequest,
    responses(
        (status = 200, description = "Обновлённое состояние канала", body = NotificationChannelDto),
        (status = 400, description = "Канал не подключён или почта не подтверждена", body = ApiErrorResponse)
    )
)]
pub async fn toggle_notification_channel(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(channel): Path<String>,
    Json(req): Json<ToggleChannelRequest>,
) -> Result<Json<NotificationChannelDto>, ApiError> {
    auth.require_session_only()?;
    let svc = messaging_svc(&state)?;
    let ch = ChannelType::parse(&channel)?;
    let email_verified = auth.0.user.email.is_some() && auth.0.user.email_verified_at.is_some();
    let updated = svc
        .toggle_channel(auth.0.user.id, ch, req.is_enabled, email_verified)
        .await?;
    Ok(Json(NotificationChannelDto::from(updated)))
}

#[utoipa::path(
    post,
    path = "/api/v1/notifications/channels/web-push",
    tag = "messaging",
    request_body = WebPushSubscribeRequest,
    responses(
        (status = 200, description = "Подписка PWA Push сохранена", body = NotificationChannelDto),
        (status = 400, description = "Некорректная подписка", body = ApiErrorResponse)
    )
)]
pub async fn subscribe_web_push(
    State(state): State<AppState>,
    auth: AuthUser,
    Json(req): Json<WebPushSubscribeRequest>,
) -> Result<Json<NotificationChannelDto>, ApiError> {
    auth.require_session_only()?;
    let svc = messaging_svc(&state)?;
    let input = WebPushSubscriptionInput {
        endpoint: req.endpoint,
        p256dh: req.p256dh,
        auth: req.auth,
    };
    let updated = svc.register_web_push(auth.0.user.id, &input).await?;
    Ok(Json(NotificationChannelDto::from(updated)))
}

#[utoipa::path(
    post,
    path = "/api/v1/webhooks/telegram",
    tag = "messaging",
    request_body = TelegramWebhookUpdate,
    responses(
        (status = 200, description = "Обновление Telegram-бота обработано", body = BotWebhookResponse),
        (status = 403, description = "Неверный секрет вебхука", body = ApiErrorResponse)
    )
)]
pub async fn telegram_bot_webhook(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(update): Json<TelegramWebhookUpdate>,
) -> Result<Json<BotWebhookResponse>, ApiError> {
    let provided = headers
        .get("X-Telegram-Bot-Api-Secret-Token")
        .and_then(|v| v.to_str().ok());
    verify_webhook_secret(
        &state,
        state.telegram_webhook_secret.as_deref(),
        "sandbox-telegram-secret",
        provided,
    )?;

    let svc = messaging_svc(&state)?;
    let mut bound = false;
    if let Some(msg) = update.message {
        if let Some(raw_token) = extract_start_token(msg.text.as_deref()) {
            let chat_id = msg.chat.id.to_string();
            bound = svc
                .complete_bot_bind(ChannelType::Telegram, raw_token, &chat_id)
                .await?;
        }
    }
    Ok(Json(BotWebhookResponse { ok: true, bound }))
}

#[utoipa::path(
    post,
    path = "/api/v1/webhooks/vk",
    tag = "messaging",
    request_body = VkWebhookUpdate,
    responses(
        (status = 200, description = "Обновление бота ВКонтакте обработано", body = BotWebhookResponse),
        (status = 403, description = "Неверный секрет вебхука", body = ApiErrorResponse)
    )
)]
pub async fn vk_bot_webhook(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(update): Json<VkWebhookUpdate>,
) -> Result<Json<BotWebhookResponse>, ApiError> {
    let header_secret = headers
        .get("X-VK-Webhook-Secret")
        .and_then(|v| v.to_str().ok());
    verify_webhook_secret(
        &state,
        state.vk_webhook_secret.as_deref(),
        "sandbox-vk-secret",
        update.secret.as_deref().or(header_secret),
    )?;

    let svc = messaging_svc(&state)?;
    let mut bound = false;
    if let Some(obj) = update.object {
        if let Some(msg) = obj.message {
            let raw_token = msg
                .ref_param
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .or_else(|| extract_start_token(msg.text.as_deref()));
            let chat_id = msg.peer_id.or(msg.from_id).map(|id| id.to_string());
            if let (Some(tok), Some(cid)) = (raw_token, chat_id) {
                bound = svc
                    .complete_bot_bind(ChannelType::Vk, tok, &cid)
                    .await?;
            }
        }
    }
    Ok(Json(BotWebhookResponse { ok: true, bound }))
}

#[utoipa::path(
    post,
    path = "/api/v1/webhooks/max",
    tag = "messaging",
    request_body = MaxWebhookUpdate,
    responses(
        (status = 200, description = "Обновление бота MAX обработано", body = BotWebhookResponse),
        (status = 403, description = "Неверный секрет вебхука", body = ApiErrorResponse)
    )
)]
pub async fn max_bot_webhook(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(update): Json<MaxWebhookUpdate>,
) -> Result<Json<BotWebhookResponse>, ApiError> {
    let provided = headers
        .get("X-Max-Webhook-Secret")
        .and_then(|v| v.to_str().ok());
    verify_webhook_secret(
        &state,
        state.max_webhook_secret.as_deref(),
        "sandbox-max-secret",
        provided,
    )?;

    let svc = messaging_svc(&state)?;
    let mut bound = false;
    let raw_token = update
        .payload
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .or_else(|| extract_start_token(update.text.as_deref()));
    if let (Some(tok), Some(cid)) = (raw_token, update.chat_id.as_deref()) {
        bound = svc.complete_bot_bind(ChannelType::Max, tok, cid).await?;
    }
    Ok(Json(BotWebhookResponse { ok: true, bound }))
}

#[utoipa::path(
    get,
    path = "/api/v1/master/announcements",
    tag = "messaging",
    responses(
        (status = 200, description = "История анонсов мастера и недельный лимит", body = MasterAnnouncementListResponse),
        (status = 403, description = "Нет профиля мастера", body = ApiErrorResponse)
    )
)]
pub async fn list_master_announcements(
    State(state): State<AppState>,
    scope: MasterScope,
    Query(query): Query<AnnouncementListQuery>,
) -> Result<Json<MasterAnnouncementListResponse>, ApiError> {
    scope.require_scope("announcements:read")?;
    let svc = messaging_svc(&state)?;
    let cursor = decode_cursor(query.cursor.as_deref())?;
    let page = svc
        .list_master_announcements(scope.master_id, cursor, query.limit.unwrap_or(20))
        .await?;
    Ok(Json(MasterAnnouncementListResponse {
        items: page.items.into_iter().map(AnnouncementDto::from).collect(),
        next_cursor: page.next_cursor.map(encode_cursor),
        quota: AnnouncementQuotaDto::from(page.quota),
    }))
}

#[utoipa::path(
    post,
    path = "/api/v1/master/announcements",
    tag = "messaging",
    request_body = CreateAnnouncementRequest,
    responses(
        (status = 201, description = "Анонс поставлен в очередь доставки", body = AnnouncementDto),
        (status = 403, description = "Недоступно для API-токена или чужой QR-код", body = ApiErrorResponse),
        (status = 429, description = "Достигнут недельный антиспам-лимит", body = ApiErrorResponse)
    )
)]
pub async fn create_master_announcement(
    State(state): State<AppState>,
    scope: MasterScope,
    headers: HeaderMap,
    Json(req): Json<CreateAnnouncementRequest>,
) -> Result<(StatusCode, Json<AnnouncementDto>), ApiError> {
    // Безопасность агентного API: массовые рассылки запрещены без личного подтверждения мастера в сессии.
    if scope.principal.api_token_scopes.is_some() {
        return Err(ApiError(DomainError::Forbidden(
            "Отправка анонсов требует личного подтверждения мастера в веб-кабинете".into(),
        )));
    }
    let svc = messaging_svc(&state)?;
    let header_key = headers
        .get("Idempotency-Key")
        .and_then(|v| v.to_str().ok())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToString::to_string);
    let body_key = req
        .idempotency_key
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToString::to_string);
    let batch = svc
        .create_announcement(
            scope.master_id,
            CreateAnnouncementInput {
                title: req.title,
                body: req.body,
                target_qr_id: req.target_qr_id,
                idempotency_key: header_key.or(body_key),
            },
        )
        .await?;
    let status = if batch.deduplicated {
        StatusCode::OK
    } else {
        StatusCode::CREATED
    };
    Ok((status, Json(AnnouncementDto::from(batch.announcement))))
}

#[utoipa::path(
    get,
    path = "/api/v1/client/announcements",
    tag = "messaging",
    responses(
        (status = 200, description = "Лента анонсов от мастеров клиента", body = ClientAnnouncementListResponse),
        (status = 401, description = "Не авторизован", body = ApiErrorResponse)
    )
)]
pub async fn list_client_announcements(
    State(state): State<AppState>,
    auth: AuthUser,
    Query(query): Query<AnnouncementListQuery>,
) -> Result<Json<ClientAnnouncementListResponse>, ApiError> {
    auth.require_session_only()?;
    let svc = messaging_svc(&state)?;
    let cursor = decode_cursor(query.cursor.as_deref())?;
    let page = svc
        .list_client_announcements(auth.0.user.id, cursor, query.limit.unwrap_or(20))
        .await?;
    Ok(Json(ClientAnnouncementListResponse {
        items: page
            .items
            .into_iter()
            .map(ClientAnnouncementDto::from)
            .collect(),
        next_cursor: page.next_cursor.map(encode_cursor),
    }))
}

#[utoipa::path(
    post,
    path = "/api/v1/client/masters/{master_id}/unsubscribe",
    tag = "messaging",
    params(("master_id" = Uuid, Path, description = "Идентификатор мастера")),
    responses(
        (status = 204, description = "Клиент отписан от анонсов мастера"),
        (status = 401, description = "Не авторизован", body = ApiErrorResponse)
    )
)]
pub async fn unsubscribe_from_master(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(master_id): Path<Uuid>,
) -> Result<StatusCode, ApiError> {
    auth.require_session_only()?;
    let svc = messaging_svc(&state)?;
    svc.set_master_unsubscribe(auth.0.user.id, MasterId(master_id), true)
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

#[utoipa::path(
    post,
    path = "/api/v1/client/masters/{master_id}/resubscribe",
    tag = "messaging",
    params(("master_id" = Uuid, Path, description = "Идентификатор мастера")),
    responses(
        (status = 204, description = "Подписка на анонсы мастера возобновлена"),
        (status = 401, description = "Не авторизован", body = ApiErrorResponse)
    )
)]
pub async fn resubscribe_to_master(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(master_id): Path<Uuid>,
) -> Result<StatusCode, ApiError> {
    auth.require_session_only()?;
    let svc = messaging_svc(&state)?;
    svc.set_master_unsubscribe(auth.0.user.id, MasterId(master_id), false)
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

/// GET /unsubscribe/{token}: безопасная страница подтверждения отписки (не меняет состояние при GET-префетче почтовых сканеров).
pub async fn public_unsubscribe_preview(
    State(state): State<AppState>,
    Path(token): Path<String>,
) -> Response {
    let Some(svc) = &state.messaging else {
        return (
            StatusCode::SERVICE_UNAVAILABLE,
            [(header::CACHE_CONTROL, "no-store")],
            Html(render_unsubscribe_html(
                "error",
                "Сервис временно недоступен. Попробуйте повторить позже.",
                None,
            )),
        )
            .into_response();
    };

    match svc.verify_unsubscribe_token(&token) {
        Ok(_) => (
            StatusCode::OK,
            [(header::CACHE_CONTROL, "no-store")],
            Html(render_unsubscribe_html(
                "confirm",
                "Нажмите кнопку ниже, чтобы отписаться от коротких анонсов этого мастера. Уведомления по вашим активным заказам сохраняются.",
                Some(&token),
            )),
        )
            .into_response(),
        Err(_) => (
            StatusCode::BAD_REQUEST,
            [(header::CACHE_CONTROL, "no-store")],
            Html(render_unsubscribe_html(
                "error",
                "Ссылка отписки недействительна или устарела. Управлять подписками можно в личном кабинете.",
                None,
            )),
        )
            .into_response(),
    }
}

/// POST /unsubscribe/{token}: RFC 8058 One-Click List-Unsubscribe и подтверждение из браузера.
pub async fn public_unsubscribe_confirm(
    State(state): State<AppState>,
    Path(token): Path<String>,
) -> Response {
    let Some(svc) = &state.messaging else {
        return (
            StatusCode::SERVICE_UNAVAILABLE,
            [(header::CACHE_CONTROL, "no-store")],
            Html(render_unsubscribe_html(
                "error",
                "Сервис временно недоступен. Попробуйте повторить позже.",
                None,
            )),
        )
            .into_response();
    };

    match svc.verify_unsubscribe_token(&token) {
        Ok((master_id, user_id)) => {
            match svc.set_master_unsubscribe(user_id, master_id, true).await {
                Ok(()) | Err(DomainError::NotFound(_)) => (
                    StatusCode::OK,
                    [(header::CACHE_CONTROL, "no-store")],
                    Html(render_unsubscribe_html(
                        "done",
                        "Вы отписаны от анонсов этого мастера. Уведомления по вашим активным заказам сохраняются.",
                        None,
                    )),
                )
                    .into_response(),
                Err(_) => (
                    StatusCode::INTERNAL_SERVER_ERROR,
                    [(header::CACHE_CONTROL, "no-store")],
                    Html(render_unsubscribe_html(
                        "error",
                        "Не удалось обработать отписку. Попробуйте открыть ссылку повторно.",
                        None,
                    )),
                )
                    .into_response(),
            }
        }
        Err(_) => (
            StatusCode::BAD_REQUEST,
            [(header::CACHE_CONTROL, "no-store")],
            Html(render_unsubscribe_html(
                "error",
                "Ссылка отписки недействительна или устарела. Управлять подписками можно в личном кабинете.",
                None,
            )),
        )
            .into_response(),
    }
}

fn render_unsubscribe_html(mode: &str, message: &str, token: Option<&str>) -> String {
    let (title, badge) = match mode {
        "confirm" => ("Отписаться от анонсов?", "Отписка в один клик"),
        "done" => ("Вы отписаны от анонсов", "Готово"),
        _ => ("Не удалось подтвердить ссылку", "Ошибка ссылки"),
    };
    let action_html = if let Some(tok) = token {
        let escaped: String = tok
            .chars()
            .filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_' || *c == '.')
            .collect();
        format!(
            r#"<form method="post" action="/unsubscribe/{escaped}"><button type="submit" class="btn-primary">Подтвердить отписку</button></form>"#
        )
    } else {
        r#"<a href="/app/client/announcements" class="btn-primary">Открыть кабинет клиента</a>"#
            .to_string()
    };
    format!(
        r#"<!doctype html>
<html lang="ru">
<head>
  <meta charset="utf-8" />
  <meta name="viewport" content="width=device-width, initial-scale=1" />
  <meta name="robots" content="noindex, nofollow" />
  <title>{title} — Платформа мастеров</title>
  <style>
    :root {{ --bg:#F5F7FA; --surface:#FFFFFF; --border:#E2E8F0; --ink:#0F172A; --ink2:#475569; --primary:#0F172A; --on-primary:#FFFFFF; --jade-bg:#ECFDF5; --jade-ink:#047857; }}
    @media (prefers-color-scheme: dark) {{
      :root {{ --bg:#0B111A; --surface:#111827; --border:#1E293B; --ink:#F8FAFC; --ink2:#94A3B8; --primary:#F8FAFC; --on-primary:#0B111A; --jade-bg:rgba(16,185,129,.16); --jade-ink:#6EE7B7; }}
    }}
    body {{ margin:0; font-family:'Onest',system-ui,-apple-system,sans-serif; background:var(--bg); color:var(--ink); display:grid; place-items:center; min-height:100vh; padding:24px; }}
    main {{ max-width:440px; width:100%; background:var(--surface); border:1px solid var(--border); border-radius:20px; padding:28px; box-shadow:0 8px 24px rgba(15,23,42,.06); }}
    .badge {{ display:inline-block; padding:4px 10px; border-radius:999px; font-size:12px; font-weight:600; background:var(--jade-bg); color:var(--jade-ink); margin-bottom:12px; }}
    h1 {{ margin:0 0 10px; font-size:22px; line-height:1.25; }}
    p {{ margin:0 0 20px; font-size:15px; line-height:1.5; color:var(--ink2); }}
    .btn-primary {{ display:inline-flex; align-items:center; justify-content:center; min-height:44px; padding:0 18px; border-radius:12px; border:0; background:var(--primary); color:var(--on-primary); text-decoration:none; font-size:14px; font-weight:600; cursor:pointer; }}
  </style>
</head>
<body>
  <main>
    <span class="badge">{badge}</span>
    <h1>{title}</h1>
    <p>{message}</p>
    {action_html}
  </main>
</body>
</html>"#
    )
}
