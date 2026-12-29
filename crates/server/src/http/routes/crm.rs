use crate::http::error::ApiError;
use crate::http::extractors::{AuthUser, MasterScope};
use crate::http::AppState;
use axum::body::Body;
use axum::extract::{Path, Query, State};
use axum::http::{header, HeaderMap, HeaderValue, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::Json;
use chrono::{DateTime, Utc};
use master_platform_application::crm::CrmService;
use master_platform_domain::crm::{
    BonusEntry, ClientMasterSummary, CrmCursor, ExportFormat, MasterClient,
};
use master_platform_domain::DomainError;
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use tokio::sync::mpsc;
use tokio_stream::wrappers::ReceiverStream;
use utoipa::{IntoParams, ToSchema};
use uuid::Uuid;

#[derive(Debug, Serialize, ToSchema)]
pub struct MasterClientDto {
    pub id: Uuid,
    pub master_id: Uuid,
    pub user_id: Option<Uuid>,
    pub display_name: String,
    pub email: Option<String>,
    pub phone: Option<String>,
    pub source_qr_id: Option<Uuid>,
    pub source_label: String,
    pub notes: String,
    pub bonus_balance: i32,
    pub orders_count: i32,
    pub total_spent_kopeks: i64,
    pub last_order_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

impl From<MasterClient> for MasterClientDto {
    fn from(c: MasterClient) -> Self {
        Self {
            id: c.id,
            master_id: c.master_id.0,
            user_id: c.user_id.map(|u| u.0),
            display_name: c.display_name,
            email: c.email,
            phone: c.phone,
            source_qr_id: c.source_qr_id,
            source_label: c.source_label,
            notes: c.notes,
            bonus_balance: c.bonus_balance,
            orders_count: c.orders_count,
            total_spent_kopeks: c.total_spent_kopeks.as_i64(),
            last_order_at: c.last_order_at,
            created_at: c.created_at,
            updated_at: c.updated_at,
        }
    }
}

#[derive(Debug, Serialize, ToSchema)]
pub struct MasterClientListResponse {
    pub items: Vec<MasterClientDto>,
    pub next_cursor: Option<String>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct BonusEntryDto {
    pub id: Uuid,
    pub client_id: Uuid,
    pub order_id: Option<Uuid>,
    pub delta_points: i32,
    pub balance_after: i32,
    pub reason: String,
    pub created_at: DateTime<Utc>,
}

impl From<BonusEntry> for BonusEntryDto {
    fn from(b: BonusEntry) -> Self {
        Self {
            id: b.id,
            client_id: b.client_id,
            order_id: b.order_id.map(|o| o.0),
            delta_points: b.delta_points,
            balance_after: b.balance_after,
            reason: b.reason,
            created_at: b.created_at,
        }
    }
}

#[derive(Debug, Serialize, ToSchema)]
pub struct BonusLedgerListResponse {
    pub items: Vec<BonusEntryDto>,
    pub next_cursor: Option<String>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct ClientMasterSummaryDto {
    pub client_id: Uuid,
    pub master_id: Uuid,
    pub master_slug: String,
    pub master_display_name: String,
    pub master_specialty: String,
    pub master_city: String,
    pub master_avatar_url: Option<String>,
    pub bonus_enabled: bool,
    pub bonus_max_redeem_percent: i32,
    pub bonus_balance: i32,
    pub orders_count: i32,
    pub total_spent_kopeks: i64,
    pub source_label: String,
    pub last_order_at: Option<DateTime<Utc>>,
}

impl From<ClientMasterSummary> for ClientMasterSummaryDto {
    fn from(m: ClientMasterSummary) -> Self {
        Self {
            client_id: m.client_id,
            master_id: m.master_id.0,
            master_slug: m.master_slug,
            master_display_name: m.master_display_name,
            master_specialty: m.master_specialty,
            master_city: m.master_city,
            master_avatar_url: m.master_avatar_url,
            bonus_enabled: m.bonus_enabled,
            bonus_max_redeem_percent: m.bonus_max_redeem_percent,
            bonus_balance: m.bonus_balance,
            orders_count: m.orders_count,
            total_spent_kopeks: m.total_spent_kopeks.as_i64(),
            source_label: m.source_label,
            last_order_at: m.last_order_at,
        }
    }
}

#[derive(Debug, Serialize, ToSchema)]
pub struct ClientMasterListResponse {
    pub items: Vec<ClientMasterSummaryDto>,
    pub next_cursor: Option<String>,
}

#[derive(Debug, Deserialize, IntoParams)]
pub struct ListMasterClientsQuery {
    pub q: Option<String>,
    pub source_qr_id: Option<Uuid>,
    pub cursor: Option<String>,
    pub limit: Option<i64>,
}

#[derive(Debug, Deserialize, IntoParams)]
pub struct ListBonusLedgerQuery {
    pub cursor: Option<String>,
    pub limit: Option<i64>,
}

#[derive(Debug, Deserialize, IntoParams)]
pub struct ListClientMastersQuery {
    pub cursor: Option<String>,
    pub limit: Option<i64>,
}

#[derive(Debug, Deserialize, IntoParams)]
pub struct ExportClientsQuery {
    pub format: Option<String>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct CreateMasterClientRequest {
    pub display_name: String,
    pub email: Option<String>,
    pub phone: Option<String>,
    pub source_qr_id: Option<Uuid>,
    #[serde(default)]
    pub notes: String,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct UpdateMasterClientRequest {
    pub display_name: String,
    pub phone: Option<String>,
    #[serde(default)]
    pub notes: String,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct AdjustBonusRequest {
    pub delta_points: i32,
    pub reason: String,
}

fn encode_cursor(cursor: CrmCursor) -> String {
    format!("{}:{}", cursor.created_at.timestamp_micros(), cursor.id)
}

fn decode_cursor(raw: Option<&str>) -> Result<Option<CrmCursor>, DomainError> {
    let Some(s) = raw.map(str::trim).filter(|s| !s.is_empty()) else {
        return Ok(None);
    };
    let Some((ts_str, id_str)) = s.split_once(':') else {
        return Err(DomainError::Validation("Некорректный курсор пагинации".into()));
    };
    let micros: i64 = ts_str
        .parse()
        .map_err(|_| DomainError::Validation("Некорректная метка курсора".into()))?;
    let created_at = DateTime::from_timestamp_micros(micros)
        .ok_or_else(|| DomainError::Validation("Некорректное время курсора".into()))?;
    let id = Uuid::parse_str(id_str)
        .map_err(|_| DomainError::Validation("Некорректный идентификатор курсора".into()))?;
    Ok(Some(CrmCursor { created_at, id }))
}

fn require_crm(state: &AppState) -> Result<Arc<CrmService>, ApiError> {
    state.crm.clone().ok_or_else(|| {
        ApiError(DomainError::ServiceUnavailable(
            "База данных не подключена".into(),
        ))
    })
}

#[utoipa::path(
    get,
    path = "/api/v1/master/clients",
    tag = "crm",
    params(ListMasterClientsQuery),
    responses(
        (status = 200, description = "Список клиентов мастера (cursor-пагинация, WHERE master_id = $1)", body = MasterClientListResponse)
    )
)]
pub async fn list_master_clients(
    State(state): State<AppState>,
    scope: MasterScope,
    Query(query): Query<ListMasterClientsQuery>,
) -> Result<Json<MasterClientListResponse>, ApiError> {
    scope.require_scope("crm:read")?;
    let svc = require_crm(&state)?;
    let cursor = decode_cursor(query.cursor.as_deref())?;
    let page = svc
        .list_master_clients(
            scope.master_id,
            query.q.as_deref(),
            query.source_qr_id,
            cursor,
            query.limit.unwrap_or(20),
        )
        .await?;
    Ok(Json(MasterClientListResponse {
        items: page.items.into_iter().map(MasterClientDto::from).collect(),
        next_cursor: page.next_cursor.map(encode_cursor),
    }))
}

#[utoipa::path(
    post,
    path = "/api/v1/master/clients",
    tag = "crm",
    request_body = CreateMasterClientRequest,
    responses(
        (status = 201, description = "Клиент добавлен в CRM мастера", body = MasterClientDto),
        (status = 409, description = "Клиент с таким контактом уже существует")
    )
)]
pub async fn create_master_client(
    State(state): State<AppState>,
    scope: MasterScope,
    Json(req): Json<CreateMasterClientRequest>,
) -> Result<(StatusCode, Json<MasterClientDto>), ApiError> {
    scope.require_scope("crm:write")?;
    let svc = require_crm(&state)?;
    let created = svc
        .create_manual_client(
            scope.master_id,
            &req.display_name,
            req.email.as_deref(),
            req.phone.as_deref(),
            req.source_qr_id,
            &req.notes,
        )
        .await?;
    Ok((StatusCode::CREATED, Json(MasterClientDto::from(created))))
}

#[utoipa::path(
    patch,
    path = "/api/v1/master/clients/{id}",
    tag = "crm",
    params(("id" = Uuid, Path, description = "Идентификатор карточки клиента")),
    request_body = UpdateMasterClientRequest,
    responses(
        (status = 200, description = "Карточка клиента обновлена", body = MasterClientDto),
        (status = 403, description = "Чужой клиент")
    )
)]
pub async fn update_master_client(
    State(state): State<AppState>,
    scope: MasterScope,
    Path(id): Path<Uuid>,
    Json(req): Json<UpdateMasterClientRequest>,
) -> Result<Json<MasterClientDto>, ApiError> {
    scope.require_scope("crm:write")?;
    let svc = require_crm(&state)?;
    let updated = svc
        .update_client(
            scope.master_id,
            id,
            &req.display_name,
            req.phone.as_deref(),
            &req.notes,
        )
        .await?;
    Ok(Json(MasterClientDto::from(updated)))
}

#[utoipa::path(
    get,
    path = "/api/v1/master/clients/{id}/bonuses",
    tag = "crm",
    params(
        ("id" = Uuid, Path, description = "Идентификатор карточки клиента"),
        ListBonusLedgerQuery
    ),
    responses(
        (status = 200, description = "История бонусных операций клиента (cursor-пагинация)", body = BonusLedgerListResponse),
        (status = 403, description = "Чужой клиент")
    )
)]
pub async fn list_client_bonuses(
    State(state): State<AppState>,
    scope: MasterScope,
    Path(id): Path<Uuid>,
    Query(query): Query<ListBonusLedgerQuery>,
) -> Result<Json<BonusLedgerListResponse>, ApiError> {
    scope.require_scope("crm:read")?;
    let svc = require_crm(&state)?;
    let cursor = decode_cursor(query.cursor.as_deref())?;
    let page = svc
        .list_client_bonuses(scope.master_id, id, cursor, query.limit.unwrap_or(20))
        .await?;
    Ok(Json(BonusLedgerListResponse {
        items: page.items.into_iter().map(BonusEntryDto::from).collect(),
        next_cursor: page.next_cursor.map(encode_cursor),
    }))
}

#[utoipa::path(
    post,
    path = "/api/v1/master/clients/{id}/bonuses",
    tag = "crm",
    params(("id" = Uuid, Path, description = "Идентификатор карточки клиента")),
    request_body = AdjustBonusRequest,
    responses(
        (status = 201, description = "Бонусная операция выполнена транзакционно", body = BonusEntryDto),
        (status = 403, description = "Чужой клиент")
    )
)]
pub async fn adjust_client_bonuses(
    State(state): State<AppState>,
    scope: MasterScope,
    Path(id): Path<Uuid>,
    headers: HeaderMap,
    Json(req): Json<AdjustBonusRequest>,
) -> Result<(StatusCode, Json<BonusEntryDto>), ApiError> {
    scope.require_scope("crm:write")?;
    let svc = require_crm(&state)?;
    let idempotency_key = headers
        .get("idempotency-key")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("");
    let entry = svc
        .adjust_bonus(
            scope.master_id,
            scope.principal.user.id,
            id,
            req.delta_points,
            &req.reason,
            idempotency_key,
        )
        .await?;
    Ok((StatusCode::CREATED, Json(BonusEntryDto::from(entry))))
}

#[utoipa::path(
    get,
    path = "/api/v1/master/clients/export",
    tag = "crm",
    params(ExportClientsQuery),
    responses(
        (status = 200, description = "Выгрузка клиентской базы мастера в CSV (UTF-8 BOM) или XLSX")
    )
)]
pub async fn export_master_clients(
    State(state): State<AppState>,
    scope: MasterScope,
    Query(query): Query<ExportClientsQuery>,
) -> Result<Response, ApiError> {
    scope.require_scope("crm:read")?;
    let svc = require_crm(&state)?;
    let fmt = ExportFormat::parse(query.format.as_deref().unwrap_or("csv"))?;

    match fmt {
        ExportFormat::Csv => {
            let header_bytes = svc.csv_header_bytes()?;
            let master_id = scope.master_id;
            let (tx, rx) = mpsc::channel::<Result<Vec<u8>, std::io::Error>>(8);

            tokio::spawn(async move {
                if tx.send(Ok(header_bytes)).await.is_err() {
                    return;
                }
                let mut cursor: Option<CrmCursor> = None;
                loop {
                    match svc.fetch_export_csv_chunk(master_id, cursor, 500).await {
                        Ok((chunk, next)) => {
                            if !chunk.is_empty() && tx.send(Ok(chunk)).await.is_err() {
                                break;
                            }
                            if next.is_none() {
                                break;
                            }
                            cursor = next;
                        }
                        Err(_) => {
                            let _ = tx
                                .send(Err(std::io::Error::other("export stream error")))
                                .await;
                            break;
                        }
                    }
                }
            });

            let body = Body::from_stream(ReceiverStream::new(rx));
            let mut resp = Response::new(body);
            *resp.status_mut() = StatusCode::OK;
            resp.headers_mut().insert(
                header::CONTENT_TYPE,
                HeaderValue::from_static("text/csv; charset=utf-8"),
            );
            resp.headers_mut().insert(
                header::CONTENT_DISPOSITION,
                HeaderValue::from_static("attachment; filename=\"clients-export.csv\""),
            );
            resp.headers_mut()
                .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
            Ok(resp)
        }
        ExportFormat::Xlsx => {
            let bytes = svc.export_master_clients_xlsx(scope.master_id).await?;
            let mut resp = (StatusCode::OK, bytes).into_response();
            resp.headers_mut().insert(
                header::CONTENT_TYPE,
                HeaderValue::from_static(
                    "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
                ),
            );
            resp.headers_mut().insert(
                header::CONTENT_DISPOSITION,
                HeaderValue::from_static("attachment; filename=\"clients-export.xlsx\""),
            );
            resp.headers_mut()
                .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
            Ok(resp)
        }
    }
}

#[utoipa::path(
    get,
    path = "/api/v1/client/masters",
    tag = "crm",
    params(ListClientMastersQuery),
    responses(
        (status = 200, description = "Личный список «Мои мастера» с локальными бонусными балансами (cursor-пагинация)", body = ClientMasterListResponse)
    )
)]
pub async fn list_client_masters(
    State(state): State<AppState>,
    auth: AuthUser,
    Query(query): Query<ListClientMastersQuery>,
) -> Result<Json<ClientMasterListResponse>, ApiError> {
    auth.require_session_only()?;
    let svc = require_crm(&state)?;
    let cursor = decode_cursor(query.cursor.as_deref())?;
    let verified_email = if auth.0.user.email_verified_at.is_some() {
        auth.0.user.email.as_ref().map(|e| e.as_str())
    } else {
        None
    };
    let page = svc
        .list_my_masters(
            auth.0.user.id,
            verified_email,
            cursor,
            query.limit.unwrap_or(20),
        )
        .await?;
    Ok(Json(ClientMasterListResponse {
        items: page
            .items
            .into_iter()
            .map(ClientMasterSummaryDto::from)
            .collect(),
        next_cursor: page.next_cursor.map(encode_cursor),
    }))
}
