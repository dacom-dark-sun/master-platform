use crate::http::error::{ApiError, ApiErrorResponse};
use crate::http::extractors::{
    build_oauth_nonce_cookie, build_session_cookie, clear_oauth_nonce_cookie, clear_session_cookie,
    AuthUser, OptionalAuthUser, OAUTH_NONCE_COOKIE_NAME,
};
use crate::http::rate_limit::extract_client_ip_str;
use crate::http::AppState;
use axum::extract::{Path, Query, State};
use axum::http::{header, HeaderMap, StatusCode};
use axum::response::Redirect;
use axum::Json;
use axum_extra::extract::cookie::CookieJar;
use chrono::{DateTime, Utc};
use master_platform_domain::identity::{
    AuthProvider, ConsentRecord, ConsentType, CryptoPort, Email, OtpCode, OtpPurpose, User,
};
use master_platform_domain::DomainError;
use master_platform_infrastructure::auth::{
    verify_telegram_login, OAuthStatePayload, TelegramLoginPayload,
};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;
use uuid::Uuid;

#[derive(Debug, Serialize, ToSchema)]
pub struct AuthUserDto {
    pub id: Uuid,
    pub display_name: String,
    pub email: Option<String>,
    pub email_verified: bool,
    pub email_verified_at: Option<DateTime<Utc>>,
    pub role: String,
    pub created_at: DateTime<Utc>,
}

impl From<&User> for AuthUserDto {
    fn from(u: &User) -> Self {
        Self {
            id: u.id.0,
            display_name: u.display_name.clone(),
            email: u.email.as_ref().map(|e| e.as_str().to_string()),
            email_verified: u.email_verified_at.is_some(),
            email_verified_at: u.email_verified_at,
            role: u.role.as_str().to_string(),
            created_at: u.created_at,
        }
    }
}

#[derive(Debug, Serialize, ToSchema)]
pub struct ConsentRecordDto {
    pub id: Uuid,
    pub consent_type: String,
    pub document_version: String,
    pub entry_point: String,
    pub granted: bool,
    pub created_at: DateTime<Utc>,
}

impl From<ConsentRecord> for ConsentRecordDto {
    fn from(c: ConsentRecord) -> Self {
        Self {
            id: c.id,
            consent_type: c.consent_type.as_str().to_string(),
            document_version: c.document_version,
            entry_point: c.entry_point,
            granted: c.granted,
            created_at: c.created_at,
        }
    }
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct RequestOtpRequest {
    pub email: String,
    #[serde(default)]
    pub purpose: Option<String>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct RequestOtpResponse {
    pub expires_in_seconds: i64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sandbox_code: Option<String>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct VerifyOtpRequest {
    pub email: String,
    pub code: String,
    #[serde(default)]
    pub display_name: Option<String>,
    #[serde(default)]
    pub consent_pdn: bool,
    #[serde(default)]
    pub consent_marketing: bool,
    #[serde(default)]
    pub entry_point: Option<String>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct ConfirmEmailRequest {
    pub email: String,
    pub code: String,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct AuthSessionResponse {
    pub user: AuthUserDto,
    pub is_new_user: bool,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct AuthMeResponse {
    pub user: AuthUserDto,
    pub consents: Vec<ConsentRecordDto>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct RecordConsentRequest {
    pub consent_type: String,
    pub granted: bool,
    #[serde(default)]
    pub entry_point: Option<String>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct TelegramLoginRequest {
    pub id: i64,
    pub first_name: String,
    #[serde(default)]
    pub last_name: Option<String>,
    #[serde(default)]
    pub username: Option<String>,
    #[serde(default)]
    pub photo_url: Option<String>,
    pub auth_date: i64,
    pub hash: String,
    #[serde(default)]
    pub consent_pdn: bool,
    #[serde(default)]
    pub consent_marketing: bool,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct OAuthStartQuery {
    #[serde(default)]
    pub qr_src: Option<String>,
    #[serde(default)]
    pub consent_pdn: Option<bool>,
    #[serde(default)]
    pub consent_marketing: Option<bool>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct OAuthCallbackQuery {
    pub code: String,
    pub state: String,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct OAuthStartResponse {
    pub provider: String,
    pub configured: bool,
    pub state: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub auth_url: Option<String>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct SandboxLoginRequest {
    pub email: String,
    #[serde(default)]
    pub display_name: Option<String>,
    #[serde(default)]
    pub role: Option<String>,
}

fn sanitize_entry_point(raw: Option<&str>, default: &'static str) -> &'static str {
    match raw.map(str::trim) {
        Some("email_otp_login") => "email_otp_login",
        Some("email_otp_registration") => "email_otp_registration",
        Some("account_settings") => "account_settings",
        Some("oauth_vk") => "oauth_vk",
        Some("oauth_yandex") => "oauth_yandex",
        Some("telegram_login") => "telegram_login",
        Some("dev_sandbox") => "dev_sandbox",
        _ => default,
    }
}

fn clamp_display_name(raw: &str) -> String {
    raw.trim().chars().take(80).collect()
}

fn percent_encode_query(val: &str) -> String {
    let mut out = String::with_capacity(val.len());
    for b in val.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(b as char);
            }
            _ => {
                out.push_str(&format!("%{b:02X}"));
            }
        }
    }
    out
}

fn sanitize_qr_src(raw: Option<String>) -> Option<String> {
    let val = raw?.trim().to_string();
    if val.is_empty() || val.len() > 64 {
        return None;
    }
    if val
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
    {
        Some(val)
    } else {
        None
    }
}

fn require_identity(
    state: &AppState,
) -> Result<&std::sync::Arc<master_platform_application::identity::IdentityService>, ApiError> {
    state.identity.as_ref().ok_or_else(|| {
        ApiError(DomainError::ServiceUnavailable(
            "Модуль авторизации недоступен без базы данных".into(),
        ))
    })
}

fn hash_request_ip(state: &AppState, headers: &HeaderMap) -> String {
    let ip = extract_client_ip_str(headers);
    state.crypto.hash_secret(&ip)
}

fn hash_user_agent(state: &AppState, headers: &HeaderMap) -> Option<String> {
    headers
        .get(header::USER_AGENT)
        .and_then(|v| v.to_str().ok())
        .map(|ua| state.crypto.hash_secret(ua))
}

#[utoipa::path(
    post,
    path = "/api/v1/auth/email/request-otp",
    tag = "auth",
    request_body = RequestOtpRequest,
    responses(
        (status = 200, description = "Одноразовый код отправлен на почту", body = RequestOtpResponse),
        (status = 401, description = "Требуется авторизация для verify_email", body = ApiErrorResponse),
        (status = 422, description = "Некорректный адрес электронной почты", body = ApiErrorResponse),
        (status = 429, description = "Превышен лимит запросов кода", body = ApiErrorResponse),
        (status = 503, description = "Почтовый шлюз временно недоступен", body = ApiErrorResponse)
    )
)]
pub async fn request_email_otp(
    State(state): State<AppState>,
    OptionalAuthUser(principal): OptionalAuthUser,
    Json(req): Json<RequestOtpRequest>,
) -> Result<Json<RequestOtpResponse>, ApiError> {
    let identity = require_identity(&state)?;
    let email = Email::parse(&req.email)?;
    let purpose = match req.purpose.as_deref() {
        Some("verify_email") => OtpPurpose::VerifyEmail,
        None | Some("login") => OtpPurpose::Login,
        _ => {
            return Err(ApiError(DomainError::Validation(
                "Некорректное назначение одноразового кода".into(),
            )))
        }
    };

    let result = identity
        .request_email_otp(email, purpose, principal.map(|p| p.user.id))
        .await?;

    Ok(Json(RequestOtpResponse {
        expires_in_seconds: result.expires_in_seconds,
        sandbox_code: result.sandbox_code,
    }))
}

#[utoipa::path(
    post,
    path = "/api/v1/auth/email/verify-otp",
    tag = "auth",
    request_body = VerifyOtpRequest,
    responses(
        (status = 200, description = "Успешный вход и установка cookie сессии", body = AuthSessionResponse),
        (status = 403, description = "Аккаунт заблокирован", body = ApiErrorResponse),
        (status = 422, description = "Неверный код или отсутствует согласие 152-ФЗ", body = ApiErrorResponse),
        (status = 429, description = "Превышено число попыток ввода кода", body = ApiErrorResponse)
    )
)]
pub async fn verify_email_otp(
    State(state): State<AppState>,
    headers: HeaderMap,
    jar: CookieJar,
    Json(req): Json<VerifyOtpRequest>,
) -> Result<(CookieJar, Json<AuthSessionResponse>), ApiError> {
    let identity = require_identity(&state)?;
    let email = Email::parse(&req.email)?;
    let code = OtpCode::parse(&req.code)?;
    let ip_hash = hash_request_ip(&state, &headers);
    let ua_hash = hash_user_agent(&state, &headers);
    let entry_point = sanitize_entry_point(req.entry_point.as_deref(), "email_otp_login");

    let login = identity
        .verify_email_otp_login(
            email,
            code,
            req.display_name,
            req.consent_pdn,
            req.consent_marketing,
            entry_point,
            Some(&ip_hash),
            ua_hash.as_deref(),
        )
        .await?;

    let is_https = state.public_url.starts_with("https://");
    let jar = jar.add(build_session_cookie(login.session_token, is_https));

    Ok((
        jar,
        Json(AuthSessionResponse {
            user: AuthUserDto::from(&login.user),
            is_new_user: login.is_new_user,
        }),
    ))
}

#[utoipa::path(
    post,
    path = "/api/v1/auth/email/confirm",
    tag = "auth",
    request_body = ConfirmEmailRequest,
    responses(
        (status = 200, description = "Электронная почта подтверждена", body = AuthUserDto),
        (status = 401, description = "Требуется авторизация", body = ApiErrorResponse),
        (status = 403, description = "Код относится к другому аккаунту", body = ApiErrorResponse),
        (status = 409, description = "Почта уже занята другим аккаунтом", body = ApiErrorResponse),
        (status = 422, description = "Неверный код подтверждения", body = ApiErrorResponse)
    )
)]
pub async fn confirm_email(
    State(state): State<AppState>,
    auth: AuthUser,
    Json(req): Json<ConfirmEmailRequest>,
) -> Result<Json<AuthUserDto>, ApiError> {
    auth.require_session_only()?;
    let identity = require_identity(&state)?;
    let email = Email::parse(&req.email)?;
    let code = OtpCode::parse(&req.code)?;
    let updated = identity
        .confirm_user_email(auth.0.user.id, email, code)
        .await?;
    Ok(Json(AuthUserDto::from(&updated)))
}

#[utoipa::path(
    post,
    path = "/api/v1/auth/telegram",
    tag = "auth",
    request_body = TelegramLoginRequest,
    responses(
        (status = 200, description = "Успешный вход через Telegram", body = AuthSessionResponse),
        (status = 403, description = "Подпись Telegram не прошла проверку", body = ApiErrorResponse),
        (status = 422, description = "Некорректные данные или отсутствует согласие 152-ФЗ", body = ApiErrorResponse),
        (status = 503, description = "Вход через Telegram не настроен", body = ApiErrorResponse)
    )
)]
pub async fn telegram_login(
    State(state): State<AppState>,
    headers: HeaderMap,
    jar: CookieJar,
    Json(req): Json<TelegramLoginRequest>,
) -> Result<(CookieJar, Json<AuthSessionResponse>), ApiError> {
    let identity = require_identity(&state)?;
    let bot_token = state.telegram_bot_token.as_deref().unwrap_or("");
    let payload = TelegramLoginPayload {
        id: req.id,
        first_name: req.first_name.clone(),
        last_name: req.last_name.clone(),
        username: req.username.clone(),
        photo_url: req.photo_url.clone(),
        auth_date: req.auth_date,
        hash: req.hash,
    };
    verify_telegram_login(&payload, bot_token, Utc::now().timestamp())?;

    let display_name = clamp_display_name(&match &req.last_name {
        Some(last) if !last.trim().is_empty() => format!("{} {}", req.first_name.trim(), last.trim()),
        _ => req.first_name.trim().to_string(),
    });
    let ip_hash = hash_request_ip(&state, &headers);
    let ua_hash = hash_user_agent(&state, &headers);

    let login = identity
        .login_with_provider(
            AuthProvider::Telegram,
            &req.id.to_string(),
            req.username.as_deref(),
            &display_name,
            None,
            false,
            req.consent_pdn,
            req.consent_marketing,
            "telegram_login",
            Some(&ip_hash),
            ua_hash.as_deref(),
        )
        .await?;

    let is_https = state.public_url.starts_with("https://");
    let jar = jar.add(build_session_cookie(login.session_token, is_https));

    Ok((
        jar,
        Json(AuthSessionResponse {
            user: AuthUserDto::from(&login.user),
            is_new_user: login.is_new_user,
        }),
    ))
}

#[utoipa::path(
    get,
    path = "/api/v1/auth/oauth/{provider}/start",
    tag = "auth",
    params(
        ("provider" = String, Path, description = "Провайдер OAuth: vk или yandex"),
        ("qr_src" = Option<String>, Query, description = "Необязательный код QR-источника (ASCII буквы, цифры, - и _)"),
        ("consent_pdn" = Option<bool>, Query, description = "Явное согласие 152-ФЗ РФ"),
        ("consent_marketing" = Option<bool>, Query, description = "Согласие на анонсы мастеров")
    ),
    responses(
        (status = 200, description = "Подписанный state, HttpOnly nonce-cookie и ссылка авторизации", body = OAuthStartResponse),
        (status = 422, description = "Неподдерживаемый провайдер", body = ApiErrorResponse)
    )
)]
pub async fn oauth_start(
    State(state): State<AppState>,
    Path(provider): Path<String>,
    Query(query): Query<OAuthStartQuery>,
    jar: CookieJar,
) -> Result<(CookieJar, Json<OAuthStartResponse>), ApiError> {
    let provider_norm = provider.trim().to_ascii_lowercase();
    if provider_norm != "vk" && provider_norm != "yandex" {
        return Err(ApiError(DomainError::Validation(
            "Поддерживаются только провайдеры vk и yandex".into(),
        )));
    }

    let nonce = state.crypto.generate_oauth_nonce();
    let signed_state = state.crypto.sign_oauth_state(&OAuthStatePayload {
        provider: provider_norm.clone(),
        nonce: nonce.clone(),
        qr_src: sanitize_qr_src(query.qr_src),
        consent_pdn: query.consent_pdn.unwrap_or(false),
        consent_marketing: query.consent_marketing.unwrap_or(false),
        issued_at: Utc::now().timestamp(),
    })?;

    let callback = format!(
        "{}/api/v1/auth/oauth/{provider_norm}/callback",
        state.public_url.trim_end_matches('/')
    );
    let encoded_callback = percent_encode_query(&callback);
    let encoded_state = percent_encode_query(&signed_state);

    let (configured, auth_url) = match provider_norm.as_str() {
        "vk" => match &state.oauth.vk_client_id {
            Some(cid) => {
                let encoded_cid = percent_encode_query(cid);
                (
                    true,
                    Some(format!(
                        "https://oauth.vk.com/authorize?response_type=code&client_id={encoded_cid}&redirect_uri={encoded_callback}&state={encoded_state}&v=5.199"
                    )),
                )
            }
            None => (false, None),
        },
        "yandex" => match &state.oauth.yandex_client_id {
            Some(cid) => {
                let encoded_cid = percent_encode_query(cid);
                (
                    true,
                    Some(format!(
                        "https://oauth.yandex.ru/authorize?response_type=code&client_id={encoded_cid}&redirect_uri={encoded_callback}&state={encoded_state}"
                    )),
                )
            }
            None => (false, None),
        },
        _ => (false, None),
    };

    let is_https = state.public_url.starts_with("https://");
    let jar = jar.add(build_oauth_nonce_cookie(&nonce, is_https));

    Ok((
        jar,
        Json(OAuthStartResponse {
            provider: provider_norm,
            configured,
            state: signed_state,
            auth_url,
        }),
    ))
}

#[utoipa::path(
    get,
    path = "/api/v1/auth/oauth/{provider}/callback",
    tag = "auth",
    params(
        ("provider" = String, Path, description = "Провайдер OAuth: vk или yandex"),
        ("code" = String, Query, description = "Одноразовый код авторизации OAuth2"),
        ("state" = String, Query, description = "Подписанный state с одноразовым nonce")
    ),
    responses(
        (status = 303, description = "Перенаправление в /app после установки cookie сессии"),
        (status = 403, description = "Недействительный OAuth state/nonce или отказ провайдера", body = ApiErrorResponse),
        (status = 422, description = "Некорректные параметры callback или нет согласия 152-ФЗ", body = ApiErrorResponse)
    )
)]
pub async fn oauth_callback(
    State(state): State<AppState>,
    Path(provider): Path<String>,
    Query(query): Query<OAuthCallbackQuery>,
    headers: HeaderMap,
    jar: CookieJar,
) -> Result<(CookieJar, Redirect), ApiError> {
    let identity = require_identity(&state)?;
    let provider_norm = provider.trim().to_ascii_lowercase();
    if provider_norm != "vk" && provider_norm != "yandex" {
        return Err(ApiError(DomainError::Validation(
            "Поддерживаются только провайдеры vk и yandex".into(),
        )));
    }

    let state_payload = state.crypto.verify_oauth_state(&query.state)?;
    if state_payload.provider != provider_norm {
        return Err(ApiError(DomainError::Forbidden(
            "Провайдер в OAuth state не совпадает".into(),
        )));
    }

    // Привязка к браузеру и одноразовость: nonce из HttpOnly cookie обязан совпадать с подписанным state.
    let cookie_nonce = jar
        .get(OAUTH_NONCE_COOKIE_NAME)
        .map(|c| c.value().to_string())
        .ok_or_else(|| {
            ApiError(DomainError::Forbidden(
                "Отсутствует cookie подтверждения OAuth-сессии".into(),
            ))
        })?;
    if !state
        .crypto
        .verify_constant_time(&cookie_nonce, &state_payload.nonce)
    {
        return Err(ApiError(DomainError::Forbidden(
            "Недействительный nonce OAuth-сессии".into(),
        )));
    }

    let is_https = state.public_url.starts_with("https://");
    let callback_uri = format!(
        "{}/api/v1/auth/oauth/{provider_norm}/callback",
        state.public_url.trim_end_matches('/')
    );
    let exchange_res = match provider_norm.as_str() {
        "vk" => state
            .oauth
            .exchange_vk_code(&query.code, &callback_uri)
            .await
            .map(|p| (AuthProvider::Vk, p, "oauth_vk")),
        "yandex" => state
            .oauth
            .exchange_yandex_code(&query.code)
            .await
            .map(|p| (AuthProvider::Yandex, p, "oauth_yandex")),
        _ => unreachable!(),
    };
    let (auth_provider, profile, entry_point) = match exchange_res {
        Ok(v) => v,
        Err(_) => {
            let jar = jar.add(clear_oauth_nonce_cookie(is_https));
            return Ok((jar, Redirect::to("/login?oauth_error=provider_failed")));
        }
    };

    let ip_hash = hash_request_ip(&state, &headers);
    let ua_hash = hash_user_agent(&state, &headers);
    let safe_name = clamp_display_name(&profile.display_name);
    let login = match identity
        .login_with_provider(
            auth_provider,
            &profile.provider_user_id,
            profile.username.as_deref(),
            &safe_name,
            profile.email.as_ref(),
            profile.email_verified,
            state_payload.consent_pdn,
            state_payload.consent_marketing,
            entry_point,
            Some(&ip_hash),
            ua_hash.as_deref(),
        )
        .await
    {
        Ok(l) => l,
        Err(DomainError::Validation(_)) => {
            let jar = jar.add(clear_oauth_nonce_cookie(is_https));
            return Ok((jar, Redirect::to("/login?oauth_error=consent_required")));
        }
        Err(DomainError::Forbidden(_)) => {
            let jar = jar.add(clear_oauth_nonce_cookie(is_https));
            return Ok((jar, Redirect::to("/login?oauth_error=blocked")));
        }
        Err(_) => {
            let jar = jar.add(clear_oauth_nonce_cookie(is_https));
            return Ok((jar, Redirect::to("/login?oauth_error=provider_failed")));
        }
    };

    let jar = jar
        .add(clear_oauth_nonce_cookie(is_https))
        .add(build_session_cookie(login.session_token, is_https));
    let target = match sanitize_qr_src(state_payload.qr_src) {
        Some(qr) => format!("/app?qr_src={qr}"),
        None => "/app".to_string(),
    };
    Ok((jar, Redirect::to(&target)))
}

#[utoipa::path(
    post,
    path = "/api/v1/auth/sandbox-login",
    tag = "auth",
    request_body = SandboxLoginRequest,
    responses(
        (status = 200, description = "Тестовый вход в режиме DEV_SANDBOX=1", body = AuthSessionResponse),
        (status = 404, description = "Недоступно вне DEV_SANDBOX", body = ApiErrorResponse)
    )
)]
pub async fn sandbox_login(
    State(state): State<AppState>,
    headers: HeaderMap,
    jar: CookieJar,
    Json(req): Json<SandboxLoginRequest>,
) -> Result<(CookieJar, Json<AuthSessionResponse>), ApiError> {
    if !state.dev_sandbox {
        return Err(ApiError(DomainError::NotFound("Маршрут API не найден".into())));
    }
    let identity = require_identity(&state)?;
    let email = Email::parse(&req.email)?;
    let name = req
        .display_name
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| "Тестовый мастер".to_string());
    let ip_hash = hash_request_ip(&state, &headers);
    let ua_hash = hash_user_agent(&state, &headers);

    let mut login = identity
        .login_with_provider(
            AuthProvider::Sandbox,
            email.as_str(),
            None,
            &name,
            Some(&email),
            true,
            true,
            true,
            "dev_sandbox",
            Some(&ip_hash),
            ua_hash.as_deref(),
        )
        .await?;

    if req.role.as_deref() == Some("operator") {
        login.user = identity.promote_sandbox_operator(login.user.id).await?;
    }

    let is_https = state.public_url.starts_with("https://");
    let jar = jar.add(build_session_cookie(login.session_token, is_https));

    Ok((
        jar,
        Json(AuthSessionResponse {
            user: AuthUserDto::from(&login.user),
            is_new_user: login.is_new_user,
        }),
    ))
}

#[utoipa::path(
    get,
    path = "/api/v1/auth/me",
    tag = "auth",
    responses(
        (status = 200, description = "Текущий авторизованный пользователь и журнал согласий 152-ФЗ", body = AuthMeResponse),
        (status = 401, description = "Требуется авторизация", body = ApiErrorResponse)
    )
)]
pub async fn get_me(
    State(state): State<AppState>,
    auth: AuthUser,
) -> Result<Json<AuthMeResponse>, ApiError> {
    auth.require_scope("account:read")?;
    let identity = require_identity(&state)?;
    let consents = identity
        .list_consents(auth.0.user.id)
        .await?
        .into_iter()
        .map(ConsentRecordDto::from)
        .collect();
    Ok(Json(AuthMeResponse {
        user: AuthUserDto::from(&auth.0.user),
        consents,
    }))
}

#[utoipa::path(
    post,
    path = "/api/v1/auth/logout",
    tag = "auth",
    responses(
        (status = 204, description = "Сессия завершена"),
        (status = 401, description = "Требуется авторизация", body = ApiErrorResponse)
    )
)]
pub async fn logout(
    State(state): State<AppState>,
    auth: AuthUser,
    jar: CookieJar,
) -> Result<(CookieJar, StatusCode), ApiError> {
    auth.require_session_only()?;
    let identity = require_identity(&state)?;
    if let Some(session_id) = auth.0.session_id {
        identity.logout(session_id).await?;
    }
    let is_https = state.public_url.starts_with("https://");
    let jar = jar.add(clear_session_cookie(is_https));
    Ok((jar, StatusCode::NO_CONTENT))
}

#[utoipa::path(
    post,
    path = "/api/v1/auth/consents",
    tag = "auth",
    request_body = RecordConsentRequest,
    responses(
        (status = 200, description = "Согласие зафиксировано в журнале 152-ФЗ", body = ConsentRecordDto),
        (status = 401, description = "Требуется авторизация", body = ApiErrorResponse),
        (status = 422, description = "Неизвестный тип согласия", body = ApiErrorResponse)
    )
)]
pub async fn record_consent(
    State(state): State<AppState>,
    auth: AuthUser,
    headers: HeaderMap,
    Json(req): Json<RecordConsentRequest>,
) -> Result<Json<ConsentRecordDto>, ApiError> {
    auth.require_session_only()?;
    let identity = require_identity(&state)?;
    let consent_type = ConsentType::parse(&req.consent_type)?;
    let ip_hash = hash_request_ip(&state, &headers);
    let entry_point = sanitize_entry_point(req.entry_point.as_deref(), "account_settings");
    let rec = identity
        .record_consent(
            auth.0.user.id,
            consent_type,
            entry_point,
            req.granted,
            Some(&ip_hash),
        )
        .await?;
    Ok(Json(ConsentRecordDto::from(rec)))
}
