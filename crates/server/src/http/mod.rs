pub mod error;
pub mod extractors;
pub mod rate_limit;
pub mod routes;

use crate::http::error::{ApiError, ApiErrorBody, ApiErrorResponse};
use crate::http::rate_limit::{
    build_csp_header, rate_limit_middleware, security_headers_middleware, IpRateLimiter,
};
use crate::http::routes::auth::{
    confirm_email, get_me, logout, oauth_callback, oauth_start, record_consent, request_email_otp,
    sandbox_login, telegram_login, verify_email_otp, AuthMeResponse, AuthSessionResponse,
    AuthUserDto, ConfirmEmailRequest, ConsentRecordDto, OAuthStartResponse, RecordConsentRequest,
    RequestOtpRequest, RequestOtpResponse, SandboxLoginRequest, TelegramLoginRequest,
    VerifyOtpRequest,
};
use crate::http::routes::crm::{
    adjust_client_bonuses, create_master_client, export_master_clients, list_client_bonuses,
    list_client_masters, list_master_clients, update_master_client, AdjustBonusRequest,
    BonusEntryDto, BonusLedgerListResponse, ClientMasterListResponse, ClientMasterSummaryDto,
    CreateMasterClientRequest, MasterClientDto, MasterClientListResponse, UpdateMasterClientRequest,
};
use crate::http::routes::health::{healthz, metrics, HealthResponse};
use crate::http::routes::messaging::{
    create_master_announcement, list_client_announcements, list_master_announcements,
    list_notification_channels, max_bot_webhook, public_unsubscribe_confirm,
    public_unsubscribe_preview, resubscribe_to_master, start_bind_notification_channel,
    subscribe_web_push, telegram_bot_webhook, toggle_notification_channel,
    unsubscribe_from_master, vk_bot_webhook, AnnouncementDto, BotWebhookResponse,
    ClientAnnouncementDto, ClientAnnouncementListResponse, CreateAnnouncementRequest,
    MasterAnnouncementListResponse, MaxWebhookUpdate, NotificationChannelDto,
    NotificationChannelsResponse, StartBindChannelResponse, TelegramWebhookChat,
    TelegramWebhookMessage, TelegramWebhookUpdate, ToggleChannelRequest, VkWebhookMessage,
    VkWebhookObject, VkWebhookUpdate, WebPushSubscribeRequest,
};
use crate::http::routes::operator::{
    admin_anonymize_user, admin_jobs_health, admin_list_audit_log, admin_list_reports,
    admin_moderate_master, admin_resolve_report, create_abuse_report, create_master_api_token,
    list_master_api_tokens, revoke_master_api_token, self_delete_account, AbuseReportDto,
    AbuseReportListResponse, AnonymizeUserResponse, ApiTokenDto, ApiTokenListResponse,
    AuditLogEntryDto, AuditLogListResponse, CreateAbuseReportRequest, CreateApiTokenRequest,
    CreatedApiTokenResponse, FailedJobDto, JobsHealthResponse, ModerateMasterRequest,
    ModeratedMasterDto, ResolveAbuseReportRequest,
};
use crate::http::routes::orders::{
    cancel_client_order, cancel_master_order, complete_master_order, confirm_master_order_payment,
    create_client_order, list_client_orders, list_master_orders, mark_client_order_paid,
    notify_master_order_handover, start_master_order_work, upload_client_order_media,
    ConfirmPaymentRequest, CreateOrderRequest, MarkPaidRequest, NotifyHandoverRequest, OrderDto,
    OrderListResponse,
};
use crate::http::routes::qr::{
    create_master_qr_code, delete_master_qr_code, download_master_qr_code, list_master_qr_codes,
    pin_master_qr_code, redirect_qr_scan, CreateQrRequest, QrCodeDto,
};
use crate::http::routes::showcase::{
    create_catalog_item, delete_catalog_item, get_media_asset, get_my_master_profile,
    get_public_storefront, list_my_catalog_items, update_catalog_item, upload_master_media,
    upsert_my_master_profile, CatalogItemDto, MasterProfileDto, MasterProfileEnvelope,
    PublicMasterDto, PublicStorefrontDto, UploadedMediaDto, UpsertCatalogItemRequest,
    UpsertMasterProfileRequest,
};
use crate::http::routes::social::{
    cancel_master_social_post, confirm_master_social_media, connect_master_social_account,
    create_master_social_post, delete_master_social_account, duplicate_master_social_post,
    instagram_oauth_callback, instagram_oauth_start, list_master_social_accounts,
    list_master_social_posts, presign_master_social_media, preview_master_social_media,
    retry_master_social_post, update_master_social_post, upload_master_social_media_fallback,
    ConfirmSocialMediaRequest, ConnectSocialAccountRequest, CreateSocialPostRequest,
    DuplicateSocialPostRequest, InstagramOAuthStartResponse, PresignSocialMediaRequest,
    PresignedSocialUploadResponse, SocialAccountDto, SocialAccountListResponse,
    SocialMediaAssetDto, SocialPostDto, SocialPostListResponse, SocialPostTargetDto,
    SocialPostTargetRequest, UpdateSocialPostRequest,
};
use crate::http::routes::sse::events_stream;
use crate::web_embed;
use axum::extract::DefaultBodyLimit;
use axum::middleware;
use axum::routing::{any, get, patch, post, put};
use axum::{Json, Router};
use master_platform_application::crm::CrmService;
use master_platform_application::health::CheckHealth;
use master_platform_application::identity::IdentityService;
use master_platform_application::messaging::MessagingService;
use master_platform_application::operator::OperatorService;
use master_platform_application::orders::OrderService;
use master_platform_application::qr::QrService;
use master_platform_application::showcase::ShowcaseService;
use master_platform_application::social::SocialService;
use master_platform_domain::ports::MasterLookupPort;
use master_platform_domain::DomainError;
use master_platform_infrastructure::auth::{AppCrypto, OAuthClient};
use master_platform_infrastructure::realtime::PgRealtimeEventBus;
use std::sync::Arc;
use std::time::Duration;
use tower_http::compression::predicate::{DefaultPredicate, NotForContentType, Predicate};
use tower_http::compression::CompressionLayer;
use tower_http::limit::RequestBodyLimitLayer;
use tower_http::trace::TraceLayer;
use utoipa::OpenApi;

#[derive(Clone)]
pub struct AppState {
    pub check_health: Arc<CheckHealth>,
    pub identity: Option<Arc<IdentityService>>,
    pub showcase: Option<Arc<ShowcaseService>>,
    pub qr: Option<Arc<QrService>>,
    pub orders: Option<Arc<OrderService>>,
    pub crm: Option<Arc<CrmService>>,
    pub messaging: Option<Arc<MessagingService>>,
    pub operator: Option<Arc<OperatorService>>,
    pub social: Option<Arc<SocialService>>,
    pub realtime: Option<Arc<PgRealtimeEventBus>>,
    pub master_lookup: Option<Arc<dyn MasterLookupPort>>,
    pub crypto: Arc<AppCrypto>,
    pub oauth: Arc<OAuthClient>,
    pub public_url: String,
    pub telegram_bot_token: Option<String>,
    pub telegram_webhook_secret: Option<String>,
    pub vk_webhook_secret: Option<String>,
    pub max_webhook_secret: Option<String>,
    pub vapid_public_key: Option<String>,
    pub social_s3_csp_origins: Vec<String>,
    pub dev_sandbox: bool,
}

#[derive(OpenApi)]
#[openapi(
    info(
        title = "Платформа мастеров API",
        version = "0.1.0",
        description = "Версионированное REST API платформы инструментов для частных мастеров"
    ),
    paths(
        routes::health::healthz,
        openapi_json,
        routes::auth::request_email_otp,
        routes::auth::verify_email_otp,
        routes::auth::confirm_email,
        routes::auth::telegram_login,
        routes::auth::oauth_start,
        routes::auth::oauth_callback,
        routes::auth::sandbox_login,
        routes::auth::get_me,
        routes::auth::logout,
        routes::auth::record_consent,
        routes::showcase::get_my_master_profile,
        routes::showcase::upsert_my_master_profile,
        routes::showcase::list_my_catalog_items,
        routes::showcase::create_catalog_item,
        routes::showcase::update_catalog_item,
        routes::showcase::delete_catalog_item,
        routes::showcase::upload_master_media,
        routes::showcase::get_media_asset,
        routes::showcase::get_public_storefront,
        routes::qr::list_master_qr_codes,
        routes::qr::create_master_qr_code,
        routes::qr::pin_master_qr_code,
        routes::qr::delete_master_qr_code,
        routes::qr::download_master_qr_code,
        routes::orders::create_client_order,
        routes::orders::list_client_orders,
        routes::orders::upload_client_order_media,
        routes::orders::mark_client_order_paid,
        routes::orders::cancel_client_order,
        routes::orders::list_master_orders,
        routes::orders::confirm_master_order_payment,
        routes::orders::start_master_order_work,
        routes::orders::notify_master_order_handover,
        routes::orders::complete_master_order,
        routes::orders::cancel_master_order,
        routes::crm::list_master_clients,
        routes::crm::create_master_client,
        routes::crm::update_master_client,
        routes::crm::list_client_bonuses,
        routes::crm::adjust_client_bonuses,
        routes::crm::export_master_clients,
        routes::crm::list_client_masters,
        routes::messaging::list_notification_channels,
        routes::messaging::start_bind_notification_channel,
        routes::messaging::toggle_notification_channel,
        routes::messaging::subscribe_web_push,
        routes::messaging::telegram_bot_webhook,
        routes::messaging::vk_bot_webhook,
        routes::messaging::max_bot_webhook,
        routes::messaging::list_master_announcements,
        routes::messaging::create_master_announcement,
        routes::messaging::list_client_announcements,
        routes::messaging::unsubscribe_from_master,
        routes::messaging::resubscribe_to_master,
        routes::operator::create_abuse_report,
        routes::operator::self_delete_account,
        routes::operator::list_master_api_tokens,
        routes::operator::create_master_api_token,
        routes::operator::revoke_master_api_token,
        routes::operator::admin_list_reports,
        routes::operator::admin_resolve_report,
        routes::operator::admin_moderate_master,
        routes::operator::admin_anonymize_user,
        routes::operator::admin_jobs_health,
        routes::operator::admin_list_audit_log,
        routes::social::list_master_social_accounts,
        routes::social::connect_master_social_account,
        routes::social::instagram_oauth_start,
        routes::social::instagram_oauth_callback,
        routes::social::delete_master_social_account,
        routes::social::presign_master_social_media,
        routes::social::upload_master_social_media_fallback,
        routes::social::preview_master_social_media,
        routes::social::confirm_master_social_media,
        routes::social::list_master_social_posts,
        routes::social::create_master_social_post,
        routes::social::update_master_social_post,
        routes::social::cancel_master_social_post,
        routes::social::duplicate_master_social_post,
        routes::social::retry_master_social_post,
        routes::sse::events_stream
    ),
    components(schemas(
        HealthResponse,
        ApiErrorResponse,
        ApiErrorBody,
        AuthUserDto,
        ConsentRecordDto,
        RequestOtpRequest,
        RequestOtpResponse,
        VerifyOtpRequest,
        ConfirmEmailRequest,
        AuthSessionResponse,
        AuthMeResponse,
        RecordConsentRequest,
        TelegramLoginRequest,
        OAuthStartResponse,
        SandboxLoginRequest,
        MasterProfileDto,
        MasterProfileEnvelope,
        UpsertMasterProfileRequest,
        CatalogItemDto,
        UpsertCatalogItemRequest,
        UploadedMediaDto,
        PublicMasterDto,
        PublicStorefrontDto,
        QrCodeDto,
        CreateQrRequest,
        OrderDto,
        OrderListResponse,
        CreateOrderRequest,
        MarkPaidRequest,
        ConfirmPaymentRequest,
        NotifyHandoverRequest,
        MasterClientDto,
        MasterClientListResponse,
        BonusEntryDto,
        BonusLedgerListResponse,
        ClientMasterSummaryDto,
        ClientMasterListResponse,
        CreateMasterClientRequest,
        UpdateMasterClientRequest,
        AdjustBonusRequest,
        NotificationChannelDto,
        NotificationChannelsResponse,
        StartBindChannelResponse,
        ToggleChannelRequest,
        WebPushSubscribeRequest,
        AnnouncementDto,
        MasterAnnouncementListResponse,
        ClientAnnouncementDto,
        ClientAnnouncementListResponse,
        CreateAnnouncementRequest,
        BotWebhookResponse,
        TelegramWebhookUpdate,
        TelegramWebhookMessage,
        TelegramWebhookChat,
        VkWebhookUpdate,
        VkWebhookObject,
        VkWebhookMessage,
        MaxWebhookUpdate,
        CreateAbuseReportRequest,
        AbuseReportDto,
        AbuseReportListResponse,
        ResolveAbuseReportRequest,
        ModerateMasterRequest,
        ModeratedMasterDto,
        AnonymizeUserResponse,
        ApiTokenDto,
        ApiTokenListResponse,
        CreateApiTokenRequest,
        CreatedApiTokenResponse,
        FailedJobDto,
        JobsHealthResponse,
        AuditLogEntryDto,
        AuditLogListResponse,
        SocialAccountDto,
        SocialAccountListResponse,
        InstagramOAuthStartResponse,
        ConnectSocialAccountRequest,
        SocialMediaAssetDto,
        PresignSocialMediaRequest,
        PresignedSocialUploadResponse,
        ConfirmSocialMediaRequest,
        SocialPostTargetRequest,
        CreateSocialPostRequest,
        UpdateSocialPostRequest,
        DuplicateSocialPostRequest,
        SocialPostTargetDto,
        SocialPostDto,
        SocialPostListResponse
    ))
)]
pub struct ApiDoc;

#[utoipa::path(
    get,
    path = "/api/v1/openapi.json",
    tag = "system",
    responses(
        (status = 200, description = "Спецификация OpenAPI 3.1")
    )
)]
pub async fn openapi_json() -> Json<utoipa::openapi::OpenApi> {
    Json(ApiDoc::openapi())
}

async fn api_not_found() -> ApiError {
    ApiError(DomainError::NotFound("Маршрут API не найден".into()))
}

/// Middleware достоверного аудита мутирующих запросов по Bearer API-токену (`mp_live_...`).
/// Фиксирует фактический исход ПОСЛЕ выполнения обработчика: `success` (2xx), `denied` (401/403/429), `error` (иные 4xx/5xx).
async fn agent_api_audit_middleware(
    axum::extract::State(state): axum::extract::State<AppState>,
    req: axum::http::Request<axum::body::Body>,
    next: middleware::Next,
) -> axum::response::Response {
    let method = req.method().clone();
    let path = req.uri().path().to_string();
    let is_audited = matches!(
        method,
        axum::http::Method::POST
            | axum::http::Method::PUT
            | axum::http::Method::PATCH
            | axum::http::Method::DELETE
    ) || (method == axum::http::Method::GET
        && (path.starts_with("/api/v1/master/clients") || path.starts_with("/api/v1/master/orders")));
    let bearer_token = if is_audited {
        req.headers()
            .get(axum::http::header::AUTHORIZATION)
            .and_then(|v| v.to_str().ok())
            .and_then(|v| v.strip_prefix("Bearer "))
            .map(str::trim)
            .filter(|t| t.starts_with("mp_live_"))
            .map(ToString::to_string)
    } else {
        None
    };

    let principal = if let (Some(raw), Some(identity)) = (&bearer_token, &state.identity) {
        identity.authenticate_api_token(raw).await.ok().flatten()
    } else {
        None
    };

    let response = next.run(req).await;

    if let (Some(p), Some(op)) = (principal, &state.operator) {
        if let Some(token_id) = p.api_token_id {
            let status = response.status();
            let outcome = if status.is_success() {
                "success"
            } else if matches!(
                status,
                axum::http::StatusCode::UNAUTHORIZED
                    | axum::http::StatusCode::FORBIDDEN
                    | axum::http::StatusCode::TOO_MANY_REQUESTS
            ) {
                "denied"
            } else {
                "error"
            };
            if let Err(err) = op
                .record_agent_api_call(p.user.id, token_id, method.as_str(), &path, outcome)
                .await
            {
                tracing::error!(
                    error_code = err.code(),
                    outcome = outcome,
                    "failed to append agent api audit log entry"
                );
            }
        }
    }

    response
}

pub fn build_router(state: AppState) -> Router {
    let (auth_limit, api_limit, public_limit) = if state.dev_sandbox {
        (60, 600, 1800)
    } else {
        (10, 180, 600)
    };
    let csp_header = Arc::new(build_csp_header(&state.social_s3_csp_origins));
    let limiter = IpRateLimiter::new(auth_limit, api_limit, public_limit, Duration::from_secs(60));
    let compression_predicate =
        DefaultPredicate::new().and(NotForContentType::new("text/event-stream"));

    let large_upload_routes = Router::new()
        .route(
            "/api/v1/master/social-media/{id}/upload",
            put(upload_master_social_media_fallback),
        )
        .layer(DefaultBodyLimit::max(55 * 1024 * 1024))
        .layer(RequestBodyLimitLayer::new(55 * 1024 * 1024));

    let standard_routes = Router::new()
        .route("/healthz", get(healthz))
        .route("/metrics", get(metrics))
        .route("/api/v1/openapi.json", get(openapi_json))
        .route("/api/v1/events/stream", get(events_stream))
        .route("/api/v1/auth/email/request-otp", post(request_email_otp))
        .route("/api/v1/auth/email/verify-otp", post(verify_email_otp))
        .route("/api/v1/auth/email/confirm", post(confirm_email))
        .route("/api/v1/auth/telegram", post(telegram_login))
        .route("/api/v1/auth/oauth/{provider}/start", get(oauth_start))
        .route("/api/v1/auth/oauth/{provider}/callback", get(oauth_callback))
        .route("/api/v1/auth/sandbox-login", post(sandbox_login))
        .route("/api/v1/auth/me", get(get_me))
        .route("/api/v1/auth/logout", post(logout))
        .route("/api/v1/auth/consents", post(record_consent))
        .route(
            "/api/v1/master/profile",
            get(get_my_master_profile).put(upsert_my_master_profile),
        )
        .route(
            "/api/v1/master/catalog-items",
            get(list_my_catalog_items).post(create_catalog_item),
        )
        .route(
            "/api/v1/master/catalog-items/{id}",
            put(update_catalog_item).delete(delete_catalog_item),
        )
        .route("/api/v1/master/media", post(upload_master_media))
        .route("/api/v1/media/{id}", get(get_media_asset))
        .route("/api/v1/public/masters/{slug}", get(get_public_storefront))
        .route(
            "/api/v1/master/qr-codes",
            get(list_master_qr_codes).post(create_master_qr_code),
        )
        .route("/api/v1/master/qr-codes/{id}/pin", post(pin_master_qr_code))
        .route(
            "/api/v1/master/qr-codes/{id}",
            axum::routing::delete(delete_master_qr_code),
        )
        .route(
            "/api/v1/master/qr-codes/{id}/download",
            get(download_master_qr_code),
        )
        .route(
            "/api/v1/client/orders",
            get(list_client_orders).post(create_client_order),
        )
        .route(
            "/api/v1/client/orders/media/{master_slug}",
            post(upload_client_order_media),
        )
        .route(
            "/api/v1/client/orders/{id}/mark-paid",
            post(mark_client_order_paid),
        )
        .route(
            "/api/v1/client/orders/{id}/cancel",
            post(cancel_client_order),
        )
        .route("/api/v1/master/orders", get(list_master_orders))
        .route(
            "/api/v1/master/orders/{id}/confirm-payment",
            post(confirm_master_order_payment),
        )
        .route(
            "/api/v1/master/orders/{id}/start-work",
            post(start_master_order_work),
        )
        .route(
            "/api/v1/master/orders/{id}/handover",
            post(notify_master_order_handover),
        )
        .route(
            "/api/v1/master/orders/{id}/complete",
            post(complete_master_order),
        )
        .route(
            "/api/v1/master/orders/{id}/cancel",
            post(cancel_master_order),
        )
        .route(
            "/api/v1/master/clients",
            get(list_master_clients).post(create_master_client),
        )
        .route("/api/v1/master/clients/export", get(export_master_clients))
        .route("/api/v1/master/clients/{id}", patch(update_master_client))
        .route(
            "/api/v1/master/clients/{id}/bonuses",
            get(list_client_bonuses).post(adjust_client_bonuses),
        )
        .route("/api/v1/client/masters", get(list_client_masters))
        .route(
            "/api/v1/notifications/channels",
            get(list_notification_channels),
        )
        .route(
            "/api/v1/notifications/channels/{channel}/start-bind",
            post(start_bind_notification_channel),
        )
        .route(
            "/api/v1/notifications/channels/{channel}/toggle",
            post(toggle_notification_channel),
        )
        .route(
            "/api/v1/notifications/channels/web-push",
            post(subscribe_web_push),
        )
        .route("/api/v1/webhooks/telegram", post(telegram_bot_webhook))
        .route("/api/v1/webhooks/vk", post(vk_bot_webhook))
        .route("/api/v1/webhooks/max", post(max_bot_webhook))
        .route(
            "/api/v1/master/announcements",
            get(list_master_announcements).post(create_master_announcement),
        )
        .route(
            "/api/v1/master/social-accounts",
            get(list_master_social_accounts).post(connect_master_social_account),
        )
        .route(
            "/api/v1/master/social-accounts/instagram/oauth-start",
            get(instagram_oauth_start),
        )
        .route(
            "/api/v1/master/social-accounts/instagram/oauth-callback",
            get(instagram_oauth_callback),
        )
        .route(
            "/api/v1/master/social-accounts/{id}",
            axum::routing::delete(delete_master_social_account),
        )
        .route(
            "/api/v1/master/social-media/presign",
            post(presign_master_social_media),
        )
        .route(
            "/api/v1/master/social-media/{id}/preview",
            get(preview_master_social_media),
        )
        .route(
            "/api/v1/master/social-media/{id}/confirm",
            post(confirm_master_social_media),
        )
        .route(
            "/api/v1/master/social-posts",
            get(list_master_social_posts).post(create_master_social_post),
        )
        .route(
            "/api/v1/master/social-posts/{id}",
            patch(update_master_social_post).delete(cancel_master_social_post),
        )
        .route(
            "/api/v1/master/social-posts/{id}/duplicate",
            post(duplicate_master_social_post),
        )
        .route(
            "/api/v1/master/social-posts/{id}/retry",
            post(retry_master_social_post),
        )
        .route(
            "/api/v1/client/announcements",
            get(list_client_announcements),
        )
        .route(
            "/api/v1/client/masters/{master_id}/unsubscribe",
            post(unsubscribe_from_master),
        )
        .route(
            "/api/v1/client/masters/{master_id}/resubscribe",
            post(resubscribe_to_master),
        )
        .route("/api/v1/client/reports", post(create_abuse_report))
        .route("/api/v1/auth/delete-account", post(self_delete_account))
        .route(
            "/api/v1/master/api-tokens",
            get(list_master_api_tokens).post(create_master_api_token),
        )
        .route(
            "/api/v1/master/api-tokens/{id}",
            axum::routing::delete(revoke_master_api_token),
        )
        .route("/api/v1/admin/reports", get(admin_list_reports))
        .route(
            "/api/v1/admin/reports/{id}/resolve",
            post(admin_resolve_report),
        )
        .route(
            "/api/v1/admin/masters/{id}/moderate",
            post(admin_moderate_master),
        )
        .route(
            "/api/v1/admin/users/{id}/anonymize",
            post(admin_anonymize_user),
        )
        .route("/api/v1/admin/jobs", get(admin_jobs_health))
        .route("/api/v1/admin/audit-log", get(admin_list_audit_log))
        .route(
            "/unsubscribe/{token}",
            get(public_unsubscribe_preview).post(public_unsubscribe_confirm),
        )
        .route("/q/{code}", get(redirect_qr_scan))
        .route("/api", any(api_not_found))
        .route("/api/{*rest}", any(api_not_found))
        .fallback(web_embed::static_or_spa)
        .layer(RequestBodyLimitLayer::new(15 * 1024 * 1024));

    standard_routes
        .merge(large_upload_routes)
        .layer(middleware::from_fn_with_state(
            state.clone(),
            agent_api_audit_middleware,
        ))
        .layer(middleware::from_fn_with_state(
            limiter,
            rate_limit_middleware,
        ))
        .layer(middleware::from_fn_with_state(
            csp_header,
            security_headers_middleware,
        ))
        .layer(CompressionLayer::new().compress_when(compression_predicate))
        .layer(
            TraceLayer::new_for_http().make_span_with(|req: &axum::http::Request<_>| {
                tracing::info_span!(
                    "http_request",
                    method = %req.method(),
                    path = %req.uri().path()
                )
            }),
        )
        .with_state(state)
}
