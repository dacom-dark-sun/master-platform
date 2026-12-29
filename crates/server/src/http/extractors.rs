use crate::http::error::ApiError;
use crate::http::AppState;
use axum::extract::FromRequestParts;
use axum::http::header;
use axum::http::request::Parts;
use axum_extra::extract::cookie::{Cookie, CookieJar, SameSite};
use master_platform_domain::identity::{AuthenticatedPrincipal, UserRole};
use master_platform_domain::DomainError;

pub const SESSION_COOKIE_NAME: &str = "mp_session";

pub fn build_session_cookie(token: String, is_https: bool) -> Cookie<'static> {
    let mut builder = Cookie::build((SESSION_COOKIE_NAME, token))
        .path("/")
        .http_only(true)
        .same_site(SameSite::Lax)
        .max_age(axum_extra::extract::cookie::time::Duration::days(30));
    if is_https {
        builder = builder.secure(true);
    }
    builder.build()
}

pub fn clear_session_cookie(is_https: bool) -> Cookie<'static> {
    let mut builder = Cookie::build((SESSION_COOKIE_NAME, ""))
        .path("/")
        .http_only(true)
        .same_site(SameSite::Lax)
        .max_age(axum_extra::extract::cookie::time::Duration::seconds(0));
    if is_https {
        builder = builder.secure(true);
    }
    builder.build()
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

#[derive(Debug, Clone)]
pub struct OperatorScope(pub AuthenticatedPrincipal);

impl FromRequestParts<AppState> for OperatorScope {
    type Rejection = ApiError;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        let AuthUser(principal) = AuthUser::from_request_parts(parts, state).await?;
        if principal.user.role != UserRole::Operator {
            return Err(ApiError(DomainError::Forbidden(
                "Раздел доступен только оператору платформы".into(),
            )));
        }
        Ok(Self(principal))
    }
}
