use chrono::{DateTime, Utc};
use master_platform_domain::orders::{
    CreateOrderParams, DeliveryMethod, Order, OrderCursor, OrderListPage, OrderRepo, OrderStatus,
    OrderView,
};
use master_platform_domain::realtime::{EventPublisherPort, RealtimePayload};
use master_platform_domain::showcase::ShowcaseRepo;
use master_platform_domain::{DomainError, MasterId, MoneyKopeks, OrderId, Slug, UserId};
use std::sync::Arc;
use uuid::Uuid;

pub struct CreateClientOrderInput {
    pub master_slug: String,
    pub catalog_item_id: Uuid,
    pub delivery_method: String,
    pub delivery_address: String,
    pub client_comment: String,
    pub reference_photos: Vec<String>,
    pub bonus_used_points: i32,
    pub source_qr_code: Option<String>,
    pub idempotency_key: Option<String>,
}

pub struct OrderService {
    orders: Arc<dyn OrderRepo>,
    showcase: Arc<dyn ShowcaseRepo>,
    events: Arc<dyn EventPublisherPort>,
}

impl OrderService {
    pub fn new(
        orders: Arc<dyn OrderRepo>,
        showcase: Arc<dyn ShowcaseRepo>,
        events: Arc<dyn EventPublisherPort>,
    ) -> Self {
        Self {
            orders,
            showcase,
            events,
        }
    }

    pub async fn create_client_order(
        &self,
        client_user_id: UserId,
        client_display_name: String,
        input: CreateClientOrderInput,
    ) -> Result<OrderView, DomainError> {
        if let Some(key) = input
            .idempotency_key
            .as_deref()
            .map(str::trim)
            .filter(|k| !k.is_empty())
        {
            if let Some(existing) = self
                .orders
                .find_by_idempotency_key(client_user_id, key)
                .await?
            {
                return Ok(existing);
            }
        }

        let slug = Slug::parse(&input.master_slug)?;
        let master = self
            .showcase
            .find_master_by_slug(&slug)
            .await?
            .ok_or_else(|| DomainError::NotFound("Витрина мастера не найдена".into()))?;

        let items = self.showcase.list_items_by_master(master.id, true).await?;
        let item = items
            .into_iter()
            .find(|i| i.id == input.catalog_item_id)
            .ok_or_else(|| DomainError::NotFound("Позиция витрины не найдена".into()))?;

        let delivery_method = DeliveryMethod::parse(&input.delivery_method)?;
        let order = Order::create(
            &master,
            &item,
            CreateOrderParams {
                client_user_id,
                client_display_name,
                delivery_method,
                delivery_address: input.delivery_address,
                client_comment: input.client_comment,
                reference_photos: input.reference_photos,
                bonus_used_points: input.bonus_used_points,
                source_qr_code: input.source_qr_code,
                idempotency_key: input.idempotency_key,
            },
            Utc::now(),
        )?;

        let created = self.orders.insert_order(&order).await?;
        self.emit_order_event(&created, "order.created").await;
        Ok(created)
    }

    pub async fn list_master_orders(
        &self,
        master_id: MasterId,
        status_raw: Option<&str>,
        payment_state_raw: Option<&str>,
        search_raw: Option<&str>,
        min_kopeks: Option<i64>,
        max_kopeks: Option<i64>,
        date_from: Option<DateTime<Utc>>,
        date_to: Option<DateTime<Utc>>,
        cursor: Option<OrderCursor>,
        limit: i64,
    ) -> Result<OrderListPage, DomainError> {
        let status = match status_raw
            .map(str::trim)
            .filter(|s| !s.is_empty() && *s != "all")
        {
            Some(s) => Some(OrderStatus::parse(s)?),
            None => None,
        };
        let payment_state = match payment_state_raw
            .map(str::trim)
            .filter(|s| !s.is_empty() && *s != "all")
        {
            Some("unpaid") => Some("unpaid"),
            Some("partial") => Some("partial"),
            Some("paid") => Some("paid"),
            Some("not_required") => Some("not_required"),
            Some(_) => {
                return Err(DomainError::Validation(
                    "Допустимые фильтры оплаты: all, unpaid, partial, paid, not_required".into(),
                ));
            }
            None => None,
        };
        let search = search_raw
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(|s| s.chars().take(80).collect::<String>());
        let clamped_limit = limit.clamp(1, 50);
        self.orders
            .list_for_master(
                master_id,
                status,
                payment_state,
                search.as_deref(),
                min_kopeks,
                max_kopeks,
                date_from,
                date_to,
                cursor,
                clamped_limit,
            )
            .await
    }

    pub async fn list_client_orders(
        &self,
        client_user_id: UserId,
        cursor: Option<OrderCursor>,
        limit: i64,
    ) -> Result<OrderListPage, DomainError> {
        let clamped_limit = limit.clamp(1, 50);
        self.orders
            .list_for_client(client_user_id, cursor, clamped_limit)
            .await
    }

    pub async fn mark_client_paid(
        &self,
        client_user_id: UserId,
        order_id: OrderId,
        receipt_url: Option<String>,
    ) -> Result<OrderView, DomainError> {
        let mut view = self.load_client_order_strict(client_user_id, order_id).await?;
        let prev_updated_at = view.order.updated_at;
        view.order.mark_client_paid(receipt_url, Utc::now())?;
        let updated = self
            .orders
            .update_order_for_client(client_user_id, prev_updated_at, &view.order)
            .await?;
        self.emit_order_event(&updated, "order.payment_marked").await;
        Ok(updated)
    }

    pub async fn confirm_payment(
        &self,
        master_id: MasterId,
        order_id: OrderId,
        amount_kopeks: i64,
        expected_paid_kopeks: i64,
    ) -> Result<OrderView, DomainError> {
        let mut view = self.load_master_order_strict(master_id, order_id).await?;
        if view.order.paid_kopeks.as_i64() != expected_paid_kopeks {
            return Err(DomainError::Conflict(
                "Сумма подтверждённой оплаты уже изменилась — обновите заказ".into(),
            ));
        }
        let prev_updated_at = view.order.updated_at;
        view.order
            .confirm_payment(MoneyKopeks::new(amount_kopeks)?, Utc::now())?;
        let updated = self
            .orders
            .update_order_for_master(master_id, prev_updated_at, &view.order)
            .await?;
        self.emit_order_event(&updated, "order.payment_confirmed")
            .await;
        Ok(updated)
    }

    pub async fn advance_to_work(
        &self,
        master_id: MasterId,
        order_id: OrderId,
    ) -> Result<OrderView, DomainError> {
        let mut view = self.load_master_order_strict(master_id, order_id).await?;
        let prev_updated_at = view.order.updated_at;
        view.order.advance_to_work(Utc::now())?;
        let updated = self
            .orders
            .update_order_for_master(master_id, prev_updated_at, &view.order)
            .await?;
        self.emit_order_event(&updated, "order.in_progress").await;
        Ok(updated)
    }

    pub async fn notify_handover(
        &self,
        master_id: MasterId,
        order_id: OrderId,
        tracking_number: String,
        handover_note: String,
    ) -> Result<OrderView, DomainError> {
        let mut view = self.load_master_order_strict(master_id, order_id).await?;
        let prev_updated_at = view.order.updated_at;
        view.order
            .notify_handover(tracking_number, handover_note, Utc::now())?;
        let updated = self
            .orders
            .update_order_for_master(master_id, prev_updated_at, &view.order)
            .await?;
        self.emit_order_event(&updated, "order.handover_notified")
            .await;
        Ok(updated)
    }

    pub async fn complete_order(
        &self,
        master_id: MasterId,
        order_id: OrderId,
    ) -> Result<OrderView, DomainError> {
        let mut view = self.load_master_order_strict(master_id, order_id).await?;
        let prev_updated_at = view.order.updated_at;
        view.order.complete(Utc::now())?;
        let updated = self
            .orders
            .update_order_for_master(master_id, prev_updated_at, &view.order)
            .await?;
        self.emit_order_event(&updated, "order.completed").await;
        Ok(updated)
    }

    pub async fn cancel_by_master(
        &self,
        master_id: MasterId,
        order_id: OrderId,
    ) -> Result<OrderView, DomainError> {
        let mut view = self.load_master_order_strict(master_id, order_id).await?;
        let prev_updated_at = view.order.updated_at;
        view.order.cancel(Utc::now())?;
        let updated = self
            .orders
            .update_order_for_master(master_id, prev_updated_at, &view.order)
            .await?;
        self.emit_order_event(&updated, "order.cancelled").await;
        Ok(updated)
    }

    pub async fn cancel_by_client(
        &self,
        client_user_id: UserId,
        order_id: OrderId,
    ) -> Result<OrderView, DomainError> {
        let mut view = self.load_client_order_strict(client_user_id, order_id).await?;
        let prev_updated_at = view.order.updated_at;
        view.order.cancel_by_client(Utc::now())?;
        let updated = self
            .orders
            .update_order_for_client(client_user_id, prev_updated_at, &view.order)
            .await?;
        self.emit_order_event(&updated, "order.cancelled").await;
        Ok(updated)
    }

    async fn load_master_order_strict(
        &self,
        master_id: MasterId,
        order_id: OrderId,
    ) -> Result<OrderView, DomainError> {
        self.orders
            .find_for_master(master_id, order_id)
            .await?
            .ok_or_else(|| {
                DomainError::Forbidden(
                    "Заказ не найден или недоступен для текущего мастера".into(),
                )
            })
    }

    async fn load_client_order_strict(
        &self,
        client_user_id: UserId,
        order_id: OrderId,
    ) -> Result<OrderView, DomainError> {
        self.orders
            .find_for_client(client_user_id, order_id)
            .await?
            .ok_or_else(|| {
                DomainError::Forbidden(
                    "Заказ не найден или недоступен для текущего аккаунта".into(),
                )
            })
    }

    async fn emit_order_event(&self, view: &OrderView, event_type: &str) {
        let payload = RealtimePayload::OrderUpdated {
            order_id: view.order.id.0,
            master_id: view.order.master_id.0,
            status: view.order.status.as_str().to_string(),
        };
        let _ = self
            .events
            .publish(
                view.master_context.master_user_id,
                event_type,
                payload.clone(),
            )
            .await;
        if view.order.client_user_id != view.master_context.master_user_id {
            let _ = self
                .events
                .publish(view.order.client_user_id, event_type, payload)
                .await;
        }
    }
}
