use crate::http::error::ApiError;
use crate::http::extractors::{AuthUser, MasterScope};
use crate::http::routes::showcase::UploadedMediaDto;
use crate::http::AppState;
use axum::extract::{Multipart, Path, Query, State};
use axum::http::{HeaderMap, StatusCode};
use axum::Json;
use chrono::{DateTime, Utc};
use master_platform_application::orders::{CreateClientOrderInput, OrderService};
use master_platform_domain::orders::{OrderCursor, OrderListPage, OrderView};
use master_platform_domain::{DomainError, OrderId, Slug};
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use utoipa::{IntoParams, ToSchema};
use uuid::Uuid;

const MAX_CLIENT_UPLOAD_BYTES: usize = 8 * 1024 * 1024;

#[derive(Debug, Serialize, ToSchema)]
pub struct OrderDto {
    pub id: Uuid,
    pub order_number: String,
    pub master_id: Uuid,
    pub master_slug: String,
    pub master_display_name: String,
    pub client_user_id: Uuid,
    pub client_display_name: String,
    pub catalog_item_id: Option<Uuid>,
    pub item_title: String,
    pub item_category: String,
    pub item_kind: String,
    pub status: String,
    pub total_kopeks: i64,
    pub prepay_kopeks: i64,
    pub paid_kopeks: i64,
    pub remaining_kopeks: i64,
    pub kopek_hint: i32,
    pub bonus_used_points: i32,
    pub client_marked_paid: bool,
    pub client_paid_at: Option<DateTime<Utc>>,
    pub delivery_method: String,
    pub delivery_address: String,
    pub delivery_tracking_number: String,
    pub pickup_note: String,
    pub client_comment: String,
    pub handover_note: String,
    pub reference_photos: Vec<String>,
    pub payment_receipt_url: Option<String>,
    pub source_qr_code: Option<String>,
    pub payment_sbp_phone: Option<String>,
    pub payment_card_hint: Option<String>,
    pub payment_qr_url: Option<String>,
    pub payment_link: Option<String>,
    pub payment_note: String,
    pub pickup_address: String,
    pub pickup_schedule: String,
    pub pickup_contact: String,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

impl From<OrderView> for OrderDto {
    fn from(v: OrderView) -> Self {
        let remaining_kopeks = v.order.remaining_kopeks();
        Self {
            id: v.order.id.0,
            order_number: v.order.order_number,
            master_id: v.order.master_id.0,
            master_slug: v.master_context.master_slug,
            master_display_name: v.master_context.master_display_name,
            client_user_id: v.order.client_user_id.0,
            client_display_name: v.order.client_display_name,
            catalog_item_id: v.order.catalog_item_id,
            item_title: v.order.item_title,
            item_category: v.order.item_category.as_str().to_string(),
            item_kind: v.order.item_kind.as_str().to_string(),
            status: v.order.status.as_str().to_string(),
            total_kopeks: v.order.total_kopeks.as_i64(),
            prepay_kopeks: v.order.prepay_kopeks.as_i64(),
            paid_kopeks: v.order.paid_kopeks.as_i64(),
            remaining_kopeks,
            kopek_hint: v.order.kopek_hint,
            bonus_used_points: v.order.bonus_used_points,
            client_marked_paid: v.order.client_marked_paid,
            client_paid_at: v.order.client_paid_at,
            delivery_method: v.order.delivery_method.as_str().to_string(),
            delivery_address: v.order.delivery_address,
            delivery_tracking_number: v.order.delivery_tracking_number,
            pickup_note: v.order.pickup_note,
            client_comment: v.order.client_comment,
            handover_note: v.order.handover_note,
            reference_photos: v.order.reference_photos,
            payment_receipt_url: v.order.payment_receipt_url,
            source_qr_code: v.order.source_qr_code,
            payment_sbp_phone: v.master_context.payment_sbp_phone,
            payment_card_hint: v.master_context.payment_card_hint,
            payment_qr_url: v.master_context.payment_qr_url,
            payment_link: v.master_context.payment_link,
            payment_note: v.master_context.payment_note,
            pickup_address: v.master_context.pickup_address,
            pickup_schedule: v.master_context.pickup_schedule,
            pickup_contact: v.master_context.pickup_contact,
            created_at: v.order.created_at,
            updated_at: v.order.updated_at,
        }
    }
}

#[derive(Debug, Serialize, ToSchema)]
pub struct OrderListResponse {
    pub items: Vec<OrderDto>,
    pub next_cursor: Option<String>,
}

fn encode_cursor(cursor: OrderCursor) -> String {
    format!("{}:{}", cursor.created_at.timestamp_micros(), cursor.id)
}

fn decode_cursor(raw: Option<&str>) -> Result<Option<OrderCursor>, DomainError> {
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
    Ok(Some(OrderCursor { created_at, id }))
}

fn page_to_response(page: OrderListPage) -> OrderListResponse {
    OrderListResponse {
        items: page.items.into_iter().map(OrderDto::from).collect(),
        next_cursor: page.next_cursor.map(encode_cursor),
    }
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct CreateOrderRequest {
    pub master_slug: String,
    pub catalog_item_id: Uuid,
    pub delivery_method: String,
    #[serde(default)]
    pub delivery_address: String,
    #[serde(default)]
    pub client_comment: String,
    #[serde(default)]
    pub reference_photos: Vec<String>,
    #[serde(default)]
    pub bonus_used_points: i32,
    pub source_qr_code: Option<String>,
}

#[derive(Debug, Deserialize, Default, ToSchema)]
pub struct MarkPaidRequest {
    pub receipt_url: Option<String>,
}

#[derive(Debug, Deserialize, IntoParams)]
pub struct ListMasterOrdersQuery {
    pub status: Option<String>,
    pub payment_state: Option<String>,
    pub q: Option<String>,
    pub min_kopeks: Option<i64>,
    pub max_kopeks: Option<i64>,
    pub date_from: Option<DateTime<Utc>>,
    pub date_to: Option<DateTime<Utc>>,
    pub cursor: Option<String>,
    pub limit: Option<i64>,
}

#[derive(Debug, Deserialize, IntoParams)]
pub struct ListClientOrdersQuery {
    pub cursor: Option<String>,
    pub limit: Option<i64>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct ConfirmPaymentRequest {
    /// Явная сумма подтверждаемого платежа в копейках.
    pub amount_kopeks: i64,
    /// Ожидаемая ранее подтверждённая сумма в копейках (защита от двойного подтверждения при повторе).
    pub expected_paid_kopeks: i64,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct NotifyHandoverRequest {
    #[serde(default)]
    pub tracking_number: String,
    #[serde(default)]
    pub handover_note: String,
}

fn require_orders(state: &AppState) -> Result<Arc<OrderService>, ApiError> {
    state.orders.clone().ok_or_else(|| {
        ApiError(DomainError::ServiceUnavailable(
            "База данных не подключена".into(),
        ))
    })
}

#[utoipa::path(
    post,
    path = "/api/v1/client/orders",
    tag = "orders",
    request_body = CreateOrderRequest,
    responses(
        (status = 201, description = "Заявка создана", body = OrderDto),
        (status = 401, description = "Требуется вход"),
        (status = 422, description = "Ошибка валидации")
    )
)]
pub async fn create_client_order(
    State(state): State<AppState>,
    auth: AuthUser,
    headers: HeaderMap,
    Json(req): Json<CreateOrderRequest>,
) -> Result<(StatusCode, Json<OrderDto>), ApiError> {
    auth.require_session_only()?;
    let svc = require_orders(&state)?;
    let idempotency_key = headers
        .get("idempotency-key")
        .and_then(|v| v.to_str().ok())
        .map(str::to_string);

    let created = svc
        .create_client_order(
            auth.0.user.id,
            auth.0.user.display_name.clone(),
            CreateClientOrderInput {
                master_slug: req.master_slug,
                catalog_item_id: req.catalog_item_id,
                delivery_method: req.delivery_method,
                delivery_address: req.delivery_address,
                client_comment: req.client_comment,
                reference_photos: req.reference_photos,
                bonus_used_points: req.bonus_used_points,
                source_qr_code: req.source_qr_code,
                idempotency_key,
            },
        )
        .await?;
    Ok((StatusCode::CREATED, Json(OrderDto::from(created))))
}

#[utoipa::path(
    get,
    path = "/api/v1/client/orders",
    tag = "orders",
    params(ListClientOrdersQuery),
    responses(
        (status = 200, description = "Заказы клиента (cursor-пагинация)", body = OrderListResponse)
    )
)]
pub async fn list_client_orders(
    State(state): State<AppState>,
    auth: AuthUser,
    Query(query): Query<ListClientOrdersQuery>,
) -> Result<Json<OrderListResponse>, ApiError> {
    auth.require_session_only()?;
    let svc = require_orders(&state)?;
    let cursor = decode_cursor(query.cursor.as_deref())?;
    let page = svc
        .list_client_orders(auth.0.user.id, cursor, query.limit.unwrap_or(20))
        .await?;
    Ok(Json(page_to_response(page)))
}

#[utoipa::path(
    post,
    path = "/api/v1/client/orders/media/{master_slug}",
    tag = "orders",
    params(("master_slug" = String, Path, description = "Адрес витрины мастера (slug)")),
    responses(
        (status = 201, description = "Фото-референс или чек оплаты загружены и сжаты до <= 300 КБ", body = UploadedMediaDto),
        (status = 401, description = "Требуется вход")
    )
)]
pub async fn upload_client_order_media(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(master_slug): Path<String>,
    mut multipart: Multipart,
) -> Result<(StatusCode, Json<UploadedMediaDto>), ApiError> {
    auth.require_session_only()?;
    let showcase = state.showcase.clone().ok_or_else(|| {
        ApiError(DomainError::ServiceUnavailable(
            "База данных не подключена".into(),
        ))
    })?;
    let slug = Slug::parse(&master_slug)?;
    let storefront = showcase
        .get_public_storefront(&slug)
        .await?
        .ok_or_else(|| ApiError(DomainError::NotFound("Витрина мастера не найдена".into())))?;

    while let Some(field) = multipart
        .next_field()
        .await
        .map_err(|_| ApiError(DomainError::Validation("Некорректный формат multipart".into())))?
    {
        if field.name() != Some("file") {
            continue;
        }
        let bytes = field
            .bytes()
            .await
            .map_err(|_| ApiError(DomainError::Validation("Не удалось прочитать файл".into())))?;
        if bytes.len() > MAX_CLIENT_UPLOAD_BYTES {
            return Err(ApiError(DomainError::Validation(
                "Размер загружаемого фото не должен превышать 8 МБ".into(),
            )));
        }
        let stored = showcase
            .upload_media(storefront.master.id, bytes.to_vec())
            .await?;
        return Ok((
            StatusCode::CREATED,
            Json(UploadedMediaDto {
                id: stored.id,
                url: stored.url,
                content_type: stored.content_type,
                size_bytes: stored.size_bytes,
            }),
        ));
    }
    Err(ApiError(DomainError::Validation(
        "Прикрепите изображение в поле file".into(),
    )))
}

#[utoipa::path(
    post,
    path = "/api/v1/client/orders/{id}/mark-paid",
    tag = "orders",
    params(("id" = Uuid, Path, description = "Идентификатор заказа")),
    request_body = Option<MarkPaidRequest>,
    responses(
        (status = 200, description = "Отметка клиента «Я оплатил» принята (с опциональным чеком)", body = OrderDto),
        (status = 403, description = "Чужой заказ")
    )
)]
pub async fn mark_client_order_paid(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(id): Path<Uuid>,
    payload: Option<Json<MarkPaidRequest>>,
) -> Result<Json<OrderDto>, ApiError> {
    auth.require_session_only()?;
    let svc = require_orders(&state)?;
    let receipt_url = payload.and_then(|Json(body)| body.receipt_url);
    let updated = svc
        .mark_client_paid(auth.0.user.id, OrderId(id), receipt_url)
        .await?;
    Ok(Json(OrderDto::from(updated)))
}

#[utoipa::path(
    post,
    path = "/api/v1/client/orders/{id}/cancel",
    tag = "orders",
    params(("id" = Uuid, Path, description = "Идентификатор заказа")),
    responses(
        (status = 200, description = "Заказ отменён клиентом", body = OrderDto),
        (status = 403, description = "Чужой заказ")
    )
)]
pub async fn cancel_client_order(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(id): Path<Uuid>,
) -> Result<Json<OrderDto>, ApiError> {
    auth.require_session_only()?;
    let svc = require_orders(&state)?;
    let updated = svc.cancel_by_client(auth.0.user.id, OrderId(id)).await?;
    Ok(Json(OrderDto::from(updated)))
}

#[utoipa::path(
    get,
    path = "/api/v1/master/orders",
    tag = "orders",
    params(ListMasterOrdersQuery),
    responses(
        (status = 200, description = "Заказы мастера (cursor-пагинация)", body = OrderListResponse)
    )
)]
pub async fn list_master_orders(
    State(state): State<AppState>,
    scope: MasterScope,
    Query(query): Query<ListMasterOrdersQuery>,
) -> Result<Json<OrderListResponse>, ApiError> {
    scope.require_scope("orders:read")?;
    let svc = require_orders(&state)?;
    let cursor = decode_cursor(query.cursor.as_deref())?;
    let page = svc
        .list_master_orders(
            scope.master_id,
            query.status.as_deref(),
            query.payment_state.as_deref(),
            query.q.as_deref(),
            query.min_kopeks,
            query.max_kopeks,
            query.date_from,
            query.date_to,
            cursor,
            query.limit.unwrap_or(20),
        )
        .await?;
    Ok(Json(page_to_response(page)))
}

#[utoipa::path(
    post,
    path = "/api/v1/master/orders/{id}/confirm-payment",
    tag = "orders",
    params(("id" = Uuid, Path, description = "Идентификатор заказа")),
    request_body = ConfirmPaymentRequest,
    responses(
        (status = 200, description = "Оплата или доплата подтверждена мастером", body = OrderDto),
        (status = 403, description = "Чужой заказ")
    )
)]
pub async fn confirm_master_order_payment(
    State(state): State<AppState>,
    scope: MasterScope,
    Path(id): Path<Uuid>,
    Json(req): Json<ConfirmPaymentRequest>,
) -> Result<Json<OrderDto>, ApiError> {
    scope.require_scope("orders:write")?;
    let svc = require_orders(&state)?;
    let updated = svc
        .confirm_payment(
            scope.master_id,
            OrderId(id),
            req.amount_kopeks,
            req.expected_paid_kopeks,
        )
        .await?;
    Ok(Json(OrderDto::from(updated)))
}

#[utoipa::path(
    post,
    path = "/api/v1/master/orders/{id}/start-work",
    tag = "orders",
    params(("id" = Uuid, Path, description = "Идентификатор заказа")),
    responses(
        (status = 200, description = "Заказ взят в работу / запись подтверждена", body = OrderDto),
        (status = 403, description = "Чужой заказ")
    )
)]
pub async fn start_master_order_work(
    State(state): State<AppState>,
    scope: MasterScope,
    Path(id): Path<Uuid>,
) -> Result<Json<OrderDto>, ApiError> {
    scope.require_scope("orders:write")?;
    let svc = require_orders(&state)?;
    let updated = svc.advance_to_work(scope.master_id, OrderId(id)).await?;
    Ok(Json(OrderDto::from(updated)))
}

#[utoipa::path(
    post,
    path = "/api/v1/master/orders/{id}/handover",
    tag = "orders",
    params(("id" = Uuid, Path, description = "Идентификатор заказа")),
    request_body = NotifyHandoverRequest,
    responses(
        (status = 200, description = "Клиент оповещён о готовности / передан трек-номер", body = OrderDto),
        (status = 403, description = "Чужой заказ")
    )
)]
pub async fn notify_master_order_handover(
    State(state): State<AppState>,
    scope: MasterScope,
    Path(id): Path<Uuid>,
    Json(req): Json<NotifyHandoverRequest>,
) -> Result<Json<OrderDto>, ApiError> {
    scope.require_scope("orders:write")?;
    let svc = require_orders(&state)?;
    let updated = svc
        .notify_handover(
            scope.master_id,
            OrderId(id),
            req.tracking_number,
            req.handover_note,
        )
        .await?;
    Ok(Json(OrderDto::from(updated)))
}

#[utoipa::path(
    post,
    path = "/api/v1/master/orders/{id}/complete",
    tag = "orders",
    params(("id" = Uuid, Path, description = "Идентификатор заказа")),
    responses(
        (status = 200, description = "Заказ завершён (выдан / проведён)", body = OrderDto),
        (status = 403, description = "Чужой заказ")
    )
)]
pub async fn complete_master_order(
    State(state): State<AppState>,
    scope: MasterScope,
    Path(id): Path<Uuid>,
) -> Result<Json<OrderDto>, ApiError> {
    scope.require_scope("orders:write")?;
    let svc = require_orders(&state)?;
    let updated = svc.complete_order(scope.master_id, OrderId(id)).await?;
    Ok(Json(OrderDto::from(updated)))
}

#[utoipa::path(
    post,
    path = "/api/v1/master/orders/{id}/cancel",
    tag = "orders",
    params(("id" = Uuid, Path, description = "Идентификатор заказа")),
    responses(
        (status = 200, description = "Заказ отменён мастером", body = OrderDto),
        (status = 403, description = "Чужой заказ")
    )
)]
pub async fn cancel_master_order(
    State(state): State<AppState>,
    scope: MasterScope,
    Path(id): Path<Uuid>,
) -> Result<Json<OrderDto>, ApiError> {
    scope.require_scope("orders:write")?;
    let svc = require_orders(&state)?;
    let updated = svc.cancel_by_master(scope.master_id, OrderId(id)).await?;
    Ok(Json(OrderDto::from(updated)))
}
