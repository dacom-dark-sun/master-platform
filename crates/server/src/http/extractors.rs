use crate::http::error::ApiError;
use crate::http::AppState;
use axum::extract::FromRequestParts;
use axum::http::header;
use axum::http::request::Parts;
use axum_extra::extract::cookie::{Cookie, CookieJar};
use master_platform_domain::identity::{AuthenticatedPrincipal, UserRole};
use master_platform_domain::{DomainError, MasterId};

pub const SESSION_COOKIE_NAME: &str = "mp_session";
pub const OAUTH_NONCE_COOKIE_NAME: &str = "mp_oauth_nonce";

pub fn build_session_cookie(token: String, is_https: bool) -> Cookie<'static> {
    let secure = if is_https { "; Secure" } else { "" };
    Cookie::parse(format!(
        "{SESSION_COOKIE_NAME}={token}; Path=/; HttpOnly; SameSite=Lax; Max-Age=2592000{secure}"
    ))
    .expect("valid session cookie")
    .into_owned()
}

pub fn clear_session_cookie(is_https: bool) -> Cookie<'static> {
    let secure = if is_https { "; Secure" } else { "" };
    Cookie::parse(format!(
        "{SESSION_COOKIE_NAME}=; Path=/; HttpOnly; SameSite=Lax; Max-Age=0{secure}"
    ))
    .expect("valid clear cookie")
    .into_owned()
}

pub fn build_oauth_nonce_cookie(nonce: &str, is_https: bool) -> Cookie<'static> {
    let secure = if is_https { "; Secure" } else { "" };
    Cookie::parse(format!(
        "{OAUTH_NONCE_COOKIE_NAME}={nonce}; Path=/api/v1/auth/oauth; HttpOnly; SameSite=Lax; Max-Age=900{secure}"
    ))
    .expect("valid oauth nonce cookie")
    .into_owned()
}

pub fn clear_oauth_nonce_cookie(is_https: bool) -> Cookie<'static> {
    let secure = if is_https { "; Secure" } else { "" };
    Cookie::parse(format!(
        "{OAUTH_NONCE_COOKIE_NAME}=; Path=/api/v1/auth/oauth; HttpOnly; SameSite=Lax; Max-Age=0{secure}"
    ))
    .expect("valid clear oauth nonce cookie")
    .into_owned()
}

async fn resolve_principal(
    parts: &Parts,
    state: &AppState,
) -> Result<Option<AuthenticatedPrincipal>, ApiError> {
    let Some(identity) = &state.identity else {
        return Ok(None);
    };

    // 1. Bearer API-токен внешнего агента (mp_live_...)
    if let Some(auth_val) = parts
        .headers
        .get(header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
    {
        if let Some(bearer) = auth_val.strip_prefix("Bearer ").map(str::trim) {
            if let Some(principal) = identity.authenticate_api_token(bearer).await? {
                if let (Some(token_id), Some(op)) = (principal.api_token_id, &state.operator) {
                    let method = parts.method.as_str();
                    if matches!(method, "POST" | "PUT" | "PATCH" | "DELETE") {
                        // 152-ФЗ: записываем только метод и путь без query-параметров и тела.
                        let path = parts.uri.path();
                        op.record_agent_api_call(
                            principal.user.id,
                            token_id,
                            method,
                            path,
                            "success",
                        )
                        .await;
                    }
                }
                return Ok(Some(principal));
            }
        }
    }

    // 2. Cookie сессии mp_session
    let jar = CookieJar::from_headers(&parts.headers);
    if let Some(cookie) = jar.get(SESSION_COOKIE_NAME) {
        if let Some(principal) = identity.authenticate_session(cookie.value()).await? {
            return Ok(Some(principal));
        }
    }

    Ok(None)
}

#[derive(Debug, Clone)]
pub struct AuthUser(pub AuthenticatedPrincipal);

impl AuthUser {
    /// Запрещает вызов чувствительных пользовательских маршрутов через внешний API-токен.
    pub fn require_session_only(&self) -> Result<(), ApiError> {
        if self.0.api_token_scopes.is_some() {
            return Err(ApiError(DomainError::Forbidden(
                "Действие доступно только из пользовательской сессии".into(),
            )));
        }
        Ok(())
    }

    /// Проверяет, что внешний API-токен имеет нужный scope (для обычной сессии всегда Ok).
    pub fn require_scope(&self, required: &str) -> Result<(), ApiError> {
        if let Some(scopes) = &self.0.api_token_scopes {
            if !scopes.iter().any(|s| s == required) {
                return Err(ApiError(DomainError::Forbidden(format!(
                    "Токен API не имеет разрешения {required}"
                ))));
            }
        }
        Ok(())
    }
}

impl FromRequestParts<AppState> for AuthUser {
    type Rejection = ApiError;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        let Some(principal) = resolve_principal(parts, state).await? else {
            return Err(ApiError(DomainError::Unauthorized(
                "Войдите в аккаунт для выполнения действия".into(),
            )));
        };
        Ok(Self(principal))
    }
}

#[derive(Debug, Clone)]
pub struct OptionalAuthUser(pub Option<AuthenticatedPrincipal>);

impl FromRequestParts<AppState> for OptionalAuthUser {
    type Rejection = ApiError;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        let principal = resolve_principal(parts, state).await?;
        Ok(Self(principal))
    }
}

/// Экстрактор тенантной изоляции мастера: гарантирует наличие профиля мастера
/// и предоставляет `master_id` для обязательной фильтрации `WHERE master_id = $1`.
#[derive(Debug, Clone)]
pub struct MasterScope {
    pub principal: AuthenticatedPrincipal,
    pub master_id: MasterId,
}

impl MasterScope {
    pub fn require_scope(&self, required: &str) -> Result<(), ApiError> {
        if let Some(scopes) = &self.principal.api_token_scopes {
            if !scopes.iter().any(|s| s == required) {
                return Err(ApiError(DomainError::Forbidden(format!(
                    "Токен API не имеет разрешения {required}"
                ))));
            }
        }
        Ok(())
    }
}

impl FromRequestParts<AppState> for MasterScope {
    type Rejection = ApiError;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        let AuthUser(principal) = AuthUser::from_request_parts(parts, state).await?;
        let Some(lookup) = &state.master_lookup else {
            return Err(ApiError(DomainError::Forbidden(
                "Профиль мастера ещё не настроен".into(),
            )));
        };
        let Some(master_id) = lookup.find_master_id_by_user(principal.user.id).await? else {
            return Err(ApiError(DomainError::Forbidden(
                "Раздел доступен только владельцу витрины мастера".into(),
            )));
        };
        Ok(Self {
            principal,
            master_id,
        })
    }
}

#[derive(Debug, Clone)]
pub struct OperatorScope(pub AuthenticatedPrincipal);

impl FromRequestParts<AppState> for OperatorScope {
    type Rejection = ApiError;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        let auth = AuthUser::from_request_parts(parts, state).await?;
        auth.require_session_only()?;
        if auth.0.user.role != UserRole::Operator {
            return Err(ApiError(DomainError::Forbidden(
                "Раздел доступен только оператору платформы".into(),
            )));
        }
        Ok(Self(auth.0))
    }
}
