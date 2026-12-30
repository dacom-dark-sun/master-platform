use crate::http::error::{ApiError, ApiErrorResponse};
use crate::http::extractors::{clear_session_cookie, AuthUser, MasterScope, OperatorScope};
use crate::http::AppState;
use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use axum::Json;
use axum_extra::extract::cookie::CookieJar;
use chrono::{DateTime, Utc};
use master_platform_domain::operator::{
    AbuseReason, AbuseReport, AbuseReportStatus, AnonymizeUserResult, ApiTokenMeta, AuditLogEntry,
    CreateAbuseReportInput, CreateApiTokenInput, CreatedApiToken, FailedJobSummary,
    JobsHealthSummary, ModerateMasterInput, ModeratedMasterSummary, OperatorCursor,
    ResolveAbuseReportInput, ALLOWED_AGENT_SCOPES,
};
use master_platform_domain::{DomainError, MasterId, UserId};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;
use uuid::Uuid;

#[derive(Debug, Deserialize, ToSchema)]
pub struct CreateAbuseReportRequest {
    pub target_master_id: Uuid,
    pub announcement_id: Option<Uuid>,
    pub reason: String,
    pub details: String,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct AbuseReportDto {
    pub id: Uuid,
    pub reporter_user_id: Uuid,
    pub target_master_id: Uuid,
    pub target_master_slug: String,
    pub target_master_name: String,
    pub target_master_blocked: bool,
    pub target_master_broadcasts_blocked: bool,
    pub announcement_id: Option<Uuid>,
    pub reason: String,
    pub details: String,
    pub status: String,
    pub resolution_note: String,
    pub resolved_by_user_id: Option<Uuid>,
    pub created_at: DateTime<Utc>,
    pub resolved_at: Option<DateTime<Utc>>,
}

impl From<AbuseReport> for AbuseReportDto {
    fn from(r: AbuseReport) -> Self {
        Self {
            id: r.id,
            reporter_user_id: r.reporter_user_id.0,
            target_master_id: r.target_master_id.0,
            target_master_slug: r.target_master_slug,
            target_master_name: r.target_master_name,
            target_master_blocked: r.target_master_blocked,
            target_master_broadcasts_blocked: r.target_master_broadcasts_blocked,
            announcement_id: r.announcement_id,
            reason: r.reason.as_str().to_string(),
            details: r.details,
            status: r.status.as_str().to_string(),
            resolution_note: r.resolution_note,
            resolved_by_user_id: r.resolved_by_user_id.map(|u| u.0),
            created_at: r.created_at,
            resolved_at: r.resolved_at,
        }
    }
}

#[derive(Debug, Serialize, ToSchema)]
pub struct AbuseReportListResponse {
    pub items: Vec<AbuseReportDto>,
    pub next_cursor: Option<String>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct ResolveAbuseReportRequest {
    pub status: String,
    #[serde(default)]
    pub resolution_note: String,
    #[serde(default)]
    pub block_storefront: bool,
    #[serde(default)]
    pub block_broadcasts: bool,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct ModerateMasterRequest {
    pub is_blocked: Option<bool>,
    pub is_broadcasts_blocked: Option<bool>,
    #[serde(default)]
    pub note: String,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct ModeratedMasterDto {
    pub master_id: Uuid,
    pub slug: String,
    pub display_name: String,
    pub is_blocked: bool,
    pub is_broadcasts_blocked: bool,
}

impl From<ModeratedMasterSummary> for ModeratedMasterDto {
    fn from(m: ModeratedMasterSummary) -> Self {
        Self {
            master_id: m.master_id.0,
            slug: m.slug,
            display_name: m.display_name,
            is_blocked: m.is_blocked,
            is_broadcasts_blocked: m.is_broadcasts_blocked,
        }
    }
}

#[derive(Debug, Serialize, ToSchema)]
pub struct AnonymizeUserResponse {
    pub user_id: Uuid,
    pub anonymized_clients_count: i64,
    pub anonymized_orders_count: i64,
    pub revoked_sessions_count: i64,
    pub revoked_tokens_count: i64,
    pub completed_at: DateTime<Utc>,
}

impl From<AnonymizeUserResult> for AnonymizeUserResponse {
    fn from(r: AnonymizeUserResult) -> Self {
        Self {
            user_id: r.user_id.0,
            anonymized_clients_count: r.anonymized_clients_count,
            anonymized_orders_count: r.anonymized_orders_count,
            revoked_sessions_count: r.revoked_sessions_count,
            revoked_tokens_count: r.revoked_tokens_count,
            completed_at: r.completed_at,
        }
    }
}

#[derive(Debug, Serialize, ToSchema)]
pub struct ApiTokenDto {
    pub id: Uuid,
    pub name: String,
    pub prefix: String,
    pub scopes: Vec<String>,
    pub last_used_at: Option<DateTime<Utc>>,
    pub revoked_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
}

impl From<ApiTokenMeta> for ApiTokenDto {
    fn from(t: ApiTokenMeta) -> Self {
        Self {
            id: t.id,
            name: t.name,
            prefix: t.prefix,
            scopes: t.scopes,
            last_used_at: t.last_used_at,
            revoked_at: t.revoked_at,
            created_at: t.created_at,
        }
    }
}

#[derive(Debug, Serialize, ToSchema)]
pub struct ApiTokenListResponse {
    pub items: Vec<ApiTokenDto>,
    pub allowed_scopes: Vec<String>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct CreateApiTokenRequest {
    pub name: String,
    pub scopes: Vec<String>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct CreatedApiTokenResponse {
    pub token: ApiTokenDto,
    pub raw_token: String,
}

impl From<CreatedApiToken> for CreatedApiTokenResponse {
    fn from(c: CreatedApiToken) -> Self {
        Self {
            token: ApiTokenDto::from(c.meta),
            raw_token: c.raw_token,
        }
    }
}

#[derive(Debug, Serialize, ToSchema)]
pub struct FailedJobDto {
    pub id: Uuid,
    pub job_type: String,
    pub attempts: i32,
    pub max_attempts: i32,
    pub last_error_code: Option<String>,
    pub updated_at: DateTime<Utc>,
}

impl From<FailedJobSummary> for FailedJobDto {
    fn from(j: FailedJobSummary) -> Self {
        Self {
            id: j.id,
            job_type: j.job_type,
            attempts: j.attempts,
            max_attempts: j.max_attempts,
            last_error_code: j.last_error_code,
            updated_at: j.updated_at,
        }
    }
}

#[derive(Debug, Serialize, ToSchema)]
pub struct JobsHealthResponse {
    pub pending: i64,
    pub processing: i64,
    pub done: i64,
    pub failed: i64,
    pub recent_failed: Vec<FailedJobDto>,
}

impl From<JobsHealthSummary> for JobsHealthResponse {
    fn from(j: JobsHealthSummary) -> Self {
        Self {
            pending: j.pending,
            processing: j.processing,
            done: j.done,
            failed: j.failed,
            recent_failed: j.recent_failed.into_iter().map(FailedJobDto::from).collect(),
        }
    }
}

#[derive(Debug, Serialize, ToSchema)]
pub struct AuditLogEntryDto {
    pub id: Uuid,
    pub actor_user_id: Option<Uuid>,
    pub api_token_id: Option<Uuid>,
    pub action: String,
    pub target_type: String,
    pub target_id: Option<Uuid>,
    pub outcome: String,
    pub created_at: DateTime<Utc>,
}

impl From<AuditLogEntry> for AuditLogEntryDto {
    fn from(e: AuditLogEntry) -> Self {
        Self {
            id: e.id,
            actor_user_id: e.actor_user_id.map(|u| u.0),
            api_token_id: e.api_token_id,
            action: e.action,
            target_type: e.target_type,
            target_id: e.target_id,
            outcome: e.outcome,
            created_at: e.created_at,
        }
    }
}

#[derive(Debug, Serialize, ToSchema)]
pub struct AuditLogListResponse {
    pub items: Vec<AuditLogEntryDto>,
    pub next_cursor: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct AbuseReportsQuery {
    pub status: Option<String>,
    pub cursor: Option<String>,
    pub limit: Option<i64>,
}

#[derive(Debug, Deserialize)]
pub struct AuditLogQuery {
    pub cursor: Option<String>,
    pub limit: Option<i64>,
}

fn operator_svc(
    state: &AppState,
) -> Result<&std::sync::Arc<master_platform_application::operator::OperatorService>, ApiError> {
    state.operator.as_ref().ok_or_else(|| {
        ApiError(DomainError::ServiceUnavailable(
            "Сервис оператора и API-токенов недоступен без базы данных".into(),
        ))
    })
}

fn encode_cursor(c: OperatorCursor) -> String {
    format!("{}|{}", c.created_at.timestamp_micros(), c.id)
}

fn decode_cursor(raw: Option<&str>) -> Result<Option<OperatorCursor>, ApiError> {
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
    Ok(Some(OperatorCursor { created_at, id }))
}

#[utoipa::path(
    post,
    path = "/api/v1/client/reports",
    tag = "operator",
    request_body = CreateAbuseReportRequest,
    responses(
        (status = 201, description = "Жалоба отправлена оператору", body = AbuseReportDto),
        (status = 404, description = "Мастер не найден", body = ApiErrorResponse),
        (status = 422, description = "Ошибка валидации", body = ApiErrorResponse)
    )
)]
pub async fn create_abuse_report(
    State(state): State<AppState>,
    auth: AuthUser,
    Json(req): Json<CreateAbuseReportRequest>,
) -> Result<(StatusCode, Json<AbuseReportDto>), ApiError> {
    auth.require_session_only()?;
    let svc = operator_svc(&state)?;
    let reason = AbuseReason::parse(&req.reason)?;
    let report = svc
        .submit_abuse_report(
            auth.0.user.id,
            CreateAbuseReportInput {
                target_master_id: MasterId(req.target_master_id),
                announcement_id: req.announcement_id,
                reason,
                details: req.details,
            },
        )
        .await?;
    Ok((StatusCode::CREATED, Json(AbuseReportDto::from(report))))
}

#[utoipa::path(
    post,
    path = "/api/v1/auth/delete-account",
    tag = "auth",
    responses(
        (status = 200, description = "Персональные данные удалены и обезличены по 152-ФЗ РФ", body = AnonymizeUserResponse),
        (status = 401, description = "Требуется авторизация", body = ApiErrorResponse),
        (status = 403, description = "Недоступно для оператора или API-токена", body = ApiErrorResponse)
    )
)]
pub async fn self_delete_account(
    State(state): State<AppState>,
    auth: AuthUser,
    jar: CookieJar,
) -> Result<(CookieJar, Json<AnonymizeUserResponse>), ApiError> {
    auth.require_session_only()?;
    let svc = operator_svc(&state)?;
    let result = svc
        .anonymize_user_pdn(auth.0.user.id, auth.0.user.id, true)
        .await?;
    let is_https = state.public_url.starts_with("https://");
    let jar = jar.add(clear_session_cookie(is_https));
    Ok((jar, Json(AnonymizeUserResponse::from(result))))
}

#[utoipa::path(
    get,
    path = "/api/v1/master/api-tokens",
    tag = "operator",
    responses(
        (status = 200, description = "Список API-токенов мастера без секретов", body = ApiTokenListResponse),
        (status = 403, description = "Доступно только в веб-сессии мастера", body = ApiErrorResponse)
    )
)]
pub async fn list_master_api_tokens(
    State(state): State<AppState>,
    scope: MasterScope,
) -> Result<Json<ApiTokenListResponse>, ApiError> {
    if scope.principal.api_token_scopes.is_some() {
        return Err(ApiError(DomainError::Forbidden(
            "Управление API-токенами доступно только из пользовательской сессии".into(),
        )));
    }
    let svc = operator_svc(&state)?;
    let items = svc.list_api_tokens(scope.principal.user.id).await?;
    Ok(Json(ApiTokenListResponse {
        items: items.into_iter().map(ApiTokenDto::from).collect(),
        allowed_scopes: ALLOWED_AGENT_SCOPES.iter().map(|s| (*s).to_string()).collect(),
    }))
}

#[utoipa::path(
    post,
    path = "/api/v1/master/api-tokens",
    tag = "operator",
    request_body = CreateApiTokenRequest,
    responses(
        (status = 201, description = "API-токен выпущен (секрет показывается один раз)", body = CreatedApiTokenResponse),
        (status = 403, description = "Запрещённое разрешение или вызов по API-токену", body = ApiErrorResponse),
        (status = 422, description = "Ошибка валидации", body = ApiErrorResponse)
    )
)]
pub async fn create_master_api_token(
    State(state): State<AppState>,
    scope: MasterScope,
    Json(req): Json<CreateApiTokenRequest>,
) -> Result<(StatusCode, Json<CreatedApiTokenResponse>), ApiError> {
    if scope.principal.api_token_scopes.is_some() {
        return Err(ApiError(DomainError::Forbidden(
            "Выпуск API-токенов доступен только из пользовательской сессии".into(),
        )));
    }
    let svc = operator_svc(&state)?;
    let created = svc
        .create_api_token(
            scope.principal.user.id,
            CreateApiTokenInput {
                name: req.name,
                scopes: req.scopes,
            },
        )
        .await?;
    Ok((
        StatusCode::CREATED,
        Json(CreatedApiTokenResponse::from(created)),
    ))
}

#[utoipa::path(
    delete,
    path = "/api/v1/master/api-tokens/{id}",
    tag = "operator",
    params(("id" = Uuid, Path, description = "Идентификатор API-токена")),
    responses(
        (status = 204, description = "API-токен отозван"),
        (status = 403, description = "Чужой токен или вызов по API-токену", body = ApiErrorResponse)
    )
)]
pub async fn revoke_master_api_token(
    State(state): State<AppState>,
    scope: MasterScope,
    Path(id): Path<Uuid>,
) -> Result<StatusCode, ApiError> {
    if scope.principal.api_token_scopes.is_some() {
        return Err(ApiError(DomainError::Forbidden(
            "Отзыв API-токенов доступен только из пользовательской сессии".into(),
        )));
    }
    let svc = operator_svc(&state)?;
    svc.revoke_api_token(scope.principal.user.id, id).await?;
    Ok(StatusCode::NO_CONTENT)
}

#[utoipa::path(
    get,
    path = "/api/v1/admin/reports",
    tag = "operator",
    responses(
        (status = 200, description = "Список жалоб для оператора платформы", body = AbuseReportListResponse),
        (status = 403, description = "Только для оператора платформы", body = ApiErrorResponse)
    )
)]
pub async fn admin_list_reports(
    State(state): State<AppState>,
    _op: OperatorScope,
    Query(query): Query<AbuseReportsQuery>,
) -> Result<Json<AbuseReportListResponse>, ApiError> {
    let svc = operator_svc(&state)?;
    let status = match query.status.as_deref().map(str::trim).filter(|s| !s.is_empty() && *s != "all") {
        Some(raw) => Some(AbuseReportStatus::parse(raw)?),
        None => None,
    };
    let cursor = decode_cursor(query.cursor.as_deref())?;
    let page = svc
        .list_abuse_reports(status, cursor, query.limit.unwrap_or(20))
        .await?;
    Ok(Json(AbuseReportListResponse {
        items: page.items.into_iter().map(AbuseReportDto::from).collect(),
        next_cursor: page.next_cursor.map(encode_cursor),
    }))
}

#[utoipa::path(
    post,
    path = "/api/v1/admin/reports/{id}/resolve",
    tag = "operator",
    params(("id" = Uuid, Path, description = "Идентификатор жалобы")),
    request_body = ResolveAbuseReportRequest,
    responses(
        (status = 200, description = "Решение по жалобе зафиксировано", body = AbuseReportDto),
        (status = 403, description = "Только для оператора платформы", body = ApiErrorResponse),
        (status = 404, description = "Жалоба не найдена", body = ApiErrorResponse)
    )
)]
pub async fn admin_resolve_report(
    State(state): State<AppState>,
    op: OperatorScope,
    Path(id): Path<Uuid>,
    Json(req): Json<ResolveAbuseReportRequest>,
) -> Result<Json<AbuseReportDto>, ApiError> {
    let svc = operator_svc(&state)?;
    let status = AbuseReportStatus::parse(&req.status)?;
    let updated = svc
        .resolve_abuse_report(
            id,
            op.0.user.id,
            ResolveAbuseReportInput {
                status,
                resolution_note: req.resolution_note,
                block_storefront: req.block_storefront,
                block_broadcasts: req.block_broadcasts,
            },
        )
        .await?;
    Ok(Json(AbuseReportDto::from(updated)))
}

#[utoipa::path(
    post,
    path = "/api/v1/admin/masters/{id}/moderate",
    tag = "operator",
    params(("id" = Uuid, Path, description = "Идентификатор мастера")),
    request_body = ModerateMasterRequest,
    responses(
        (status = 200, description = "Ограничения мастера обновлены", body = ModeratedMasterDto),
        (status = 403, description = "Только для оператора платформы", body = ApiErrorResponse),
        (status = 404, description = "Мастер не найден", body = ApiErrorResponse)
    )
)]
pub async fn admin_moderate_master(
    State(state): State<AppState>,
    op: OperatorScope,
    Path(id): Path<Uuid>,
    Json(req): Json<ModerateMasterRequest>,
) -> Result<Json<ModeratedMasterDto>, ApiError> {
    let svc = operator_svc(&state)?;
    let summary = svc
        .moderate_master(
            MasterId(id),
            op.0.user.id,
            ModerateMasterInput {
                is_blocked: req.is_blocked,
                is_broadcasts_blocked: req.is_broadcasts_blocked,
                note: req.note,
            },
        )
        .await?;
    Ok(Json(ModeratedMasterDto::from(summary)))
}

#[utoipa::path(
    post,
    path = "/api/v1/admin/users/{id}/anonymize",
    tag = "operator",
    params(("id" = Uuid, Path, description = "Идентификатор пользователя")),
    responses(
        (status = 200, description = "Персональные данные удалены и обезличены по 152-ФЗ РФ", body = AnonymizeUserResponse),
        (status = 403, description = "Только для оператора платформы", body = ApiErrorResponse),
        (status = 404, description = "Пользователь не найден", body = ApiErrorResponse)
    )
)]
pub async fn admin_anonymize_user(
    State(state): State<AppState>,
    op: OperatorScope,
    Path(id): Path<Uuid>,
) -> Result<Json<AnonymizeUserResponse>, ApiError> {
    let svc = operator_svc(&state)?;
    let result = svc
        .anonymize_user_pdn(UserId(id), op.0.user.id, false)
        .await?;
    Ok(Json(AnonymizeUserResponse::from(result)))
}

#[utoipa::path(
    get,
    path = "/api/v1/admin/jobs",
    tag = "operator",
    responses(
        (status = 200, description = "Состояние фоновой очереди доставки jobs (без ПДн)", body = JobsHealthResponse),
        (status = 403, description = "Только для оператора платформы", body = ApiErrorResponse)
    )
)]
pub async fn admin_jobs_health(
    State(state): State<AppState>,
    _op: OperatorScope,
) -> Result<Json<JobsHealthResponse>, ApiError> {
    let svc = operator_svc(&state)?;
    let health = svc.get_jobs_health().await?;
    Ok(Json(JobsHealthResponse::from(health)))
}

#[utoipa::path(
    get,
    path = "/api/v1/admin/audit-log",
    tag = "operator",
    responses(
        (status = 200, description = "Неизменяемый журнал аудита операций (без ПДн)", body = AuditLogListResponse),
        (status = 403, description = "Только для оператора платформы", body = ApiErrorResponse)
    )
)]
pub async fn admin_list_audit_log(
    State(state): State<AppState>,
    _op: OperatorScope,
    Query(query): Query<AuditLogQuery>,
) -> Result<Json<AuditLogListResponse>, ApiError> {
    let svc = operator_svc(&state)?;
    let cursor = decode_cursor(query.cursor.as_deref())?;
    let page = svc
        .list_audit_log(cursor, query.limit.unwrap_or(30))
        .await?;
    Ok(Json(AuditLogListResponse {
        items: page.items.into_iter().map(AuditLogEntryDto::from).collect(),
        next_cursor: page.next_cursor.map(encode_cursor),
    }))
}
