use crate::showcase::{CatalogItem, ItemCategory, MasterProfile};
use crate::{DomainError, MasterId, MoneyKopeks, OrderId, UserId};
use async_trait::async_trait;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OrderKind {
    Item,
    Service,
}

impl OrderKind {
    pub fn from_category(category: ItemCategory) -> Self {
        if category.is_physical_item() {
            Self::Item
        } else {
            Self::Service
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Item => "item",
            Self::Service => "service",
        }
    }

    pub fn parse(raw: &str) -> Result<Self, DomainError> {
        match raw.trim() {
            "item" => Ok(Self::Item),
            "service" => Ok(Self::Service),
            _ => Err(DomainError::Validation(
                "Допустимые типы заказа: item, service".into(),
            )),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OrderStatus {
    New,
    AwaitingPayment,
    PaidPrepay,
    InProgress,
    ReadyHandover,
    Confirmed,
    Completed,
    Cancelled,
}

impl OrderStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::New => "new",
            Self::AwaitingPayment => "awaiting_payment",
            Self::PaidPrepay => "paid_prepay",
            Self::InProgress => "in_progress",
            Self::ReadyHandover => "ready_handover",
            Self::Confirmed => "confirmed",
            Self::Completed => "completed",
            Self::Cancelled => "cancelled",
        }
    }

    pub fn parse(raw: &str) -> Result<Self, DomainError> {
        match raw.trim() {
            "new" => Ok(Self::New),
            "awaiting_payment" => Ok(Self::AwaitingPayment),
            "paid_prepay" => Ok(Self::PaidPrepay),
            "in_progress" => Ok(Self::InProgress),
            "ready_handover" => Ok(Self::ReadyHandover),
            "confirmed" => Ok(Self::Confirmed),
            "completed" => Ok(Self::Completed),
            "cancelled" => Ok(Self::Cancelled),
            _ => Err(DomainError::Validation("Неизвестный статус заказа".into())),
        }
    }

    pub fn is_terminal(self) -> bool {
        matches!(self, Self::Completed | Self::Cancelled)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DeliveryMethod {
    Pickup,
    Cdek,
    Post,
}

impl DeliveryMethod {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Pickup => "pickup",
            Self::Cdek => "cdek",
            Self::Post => "post",
        }
    }

    pub fn parse(raw: &str) -> Result<Self, DomainError> {
        match raw.trim() {
            "pickup" => Ok(Self::Pickup),
            "cdek" => Ok(Self::Cdek),
            "post" => Ok(Self::Post),
            _ => Err(DomainError::Validation(
                "Допустимые способы получения: pickup, cdek, post".into(),
            )),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OrderMasterContext {
    pub master_user_id: UserId,
    pub master_slug: String,
    pub master_display_name: String,
    pub payment_sbp_phone: Option<String>,
    pub payment_card_hint: Option<String>,
    pub payment_qr_url: Option<String>,
    pub payment_link: Option<String>,
    pub payment_note: String,
    pub pickup_address: String,
    pub pickup_schedule: String,
    pub pickup_contact: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Order {
    pub id: OrderId,
    pub order_number: String,
    pub master_id: MasterId,
    pub client_user_id: UserId,
    pub client_display_name: String,
    pub catalog_item_id: Option<Uuid>,
    pub item_title: String,
    pub item_category: ItemCategory,
    pub item_kind: OrderKind,
    pub status: OrderStatus,
    pub total_kopeks: MoneyKopeks,
    pub prepay_kopeks: MoneyKopeks,
    pub paid_kopeks: MoneyKopeks,
    pub kopek_hint: i32,
    pub bonus_used_points: i32,
    pub client_marked_paid: bool,
    pub client_paid_at: Option<DateTime<Utc>>,
    pub delivery_method: DeliveryMethod,
    pub delivery_address: String,
    pub delivery_tracking_number: String,
    pub pickup_note: String,
    pub client_comment: String,
    pub handover_note: String,
    pub reference_photos: Vec<String>,
    pub payment_receipt_url: Option<String>,
    pub source_qr_code: Option<String>,
    pub idempotency_key: Option<String>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OrderView {
    pub order: Order,
    pub master_context: OrderMasterContext,
}

#[derive(Debug, Clone)]
pub struct CreateOrderParams {
    pub client_user_id: UserId,
    pub client_display_name: String,
    pub delivery_method: DeliveryMethod,
    pub delivery_address: String,
    pub client_comment: String,
    pub reference_photos: Vec<String>,
    pub bonus_used_points: i32,
    pub source_qr_code: Option<String>,
    pub idempotency_key: Option<String>,
}

#[derive(Debug, Clone, Copy)]
pub struct OrderCursor {
    pub created_at: DateTime<Utc>,
    pub id: Uuid,
}

#[derive(Debug, Clone)]
pub struct OrderListPage {
    pub items: Vec<OrderView>,
    pub next_cursor: Option<OrderCursor>,
}

impl Order {
    /// Создаёт новый заказ с проверкой правил предоплаты, доставки и расчётом копеечной подсказки.
    pub fn create(
        master: &MasterProfile,
        item: &CatalogItem,
        params: CreateOrderParams,
        now: DateTime<Utc>,
    ) -> Result<Self, DomainError> {
        if master.is_blocked || !master.is_published {
            return Err(DomainError::Validation(
                "Витрина мастера сейчас недоступна для новых заявок".into(),
            ));
        }
        if item.master_id != master.id {
            return Err(DomainError::Forbidden(
                "Позиция не принадлежит выбранному мастеру".into(),
            ));
        }
        if !item.is_active {
            return Err(DomainError::Validation(
                "Позиция скрыта мастером и недоступна для заявки".into(),
            ));
        }

        let item_kind = OrderKind::from_category(item.category);
        let delivery_method = match item_kind {
            OrderKind::Service => DeliveryMethod::Pickup,
            OrderKind::Item => {
                match params.delivery_method {
                    DeliveryMethod::Pickup if !master.pickup_enabled => {
                        return Err(DomainError::Validation(
                            "Самовывоз отключён в настройках мастера".into(),
                        ));
                    }
                    DeliveryMethod::Cdek if !master.delivery_cdek_enabled => {
                        return Err(DomainError::Validation(
                            "Доставка СДЭК отключена в настройках мастера".into(),
                        ));
                    }
                    DeliveryMethod::Post if !master.delivery_post_enabled => {
                        return Err(DomainError::Validation(
                            "Доставка Почтой России отключена в настройках мастера".into(),
                        ));
                    }
                    other => other,
                }
            }
        };

        let delivery_address = if matches!(delivery_method, DeliveryMethod::Cdek | DeliveryMethod::Post) {
            let trimmed = params.delivery_address.trim().to_string();
            if trimmed.chars().count() < 5 || trimmed.chars().count() > 500 {
                return Err(DomainError::Validation(
                    "Укажите адрес доставки или пункта выдачи (от 5 до 500 символов)".into(),
                ));
            }
            trimmed
        } else {
            // Минимизация ПДн (152-ФЗ): адрес доставки не хранится для самовывоза и услуг.
            String::new()
        };

        let client_comment = params.client_comment.trim().to_string();
        if client_comment.chars().count() > 600 {
            return Err(DomainError::Validation(
                "Комментарий к заявке не должен превышать 600 символов".into(),
            ));
        }

        if params.bonus_used_points < 0 {
            return Err(DomainError::Validation(
                "Количество списываемых баллов не может быть отрицательным".into(),
            ));
        }
        let base_price = i128::from(item.price_kopeks.as_i64());
        let bonus_kopeks = i128::from(params.bonus_used_points) * 100;
        if params.bonus_used_points > 0 {
            if !master.bonus_enabled {
                return Err(DomainError::Validation(
                    "Бонусная программа у этого мастера отключена".into(),
                ));
            }
            let max_pct = master.bonus_max_redeem_percent.clamp(0, 100);
            let max_bonus_kopeks = (base_price * i128::from(max_pct)) / 100;
            if bonus_kopeks > max_bonus_kopeks {
                return Err(DomainError::Validation(format!(
                    "Бонусами можно оплатить не более {max_pct} % от стоимости"
                )));
            }
        }

        let net_total_kopeks = i64::try_from((base_price - bonus_kopeks).max(0))
            .map_err(|_| DomainError::Validation("Некорректная итоговая сумма заказа".into()))?;
        let total_kopeks = MoneyKopeks::new(net_total_kopeks)?;
        let (_, raw_prepay) = item
            .prepay_mode
            .validate_and_compute(item.price_kopeks, item.prepay_value)?;
        let prepay_kopeks = MoneyKopeks::new(raw_prepay.as_i64().min(total_kopeks.as_i64()))?;

        let id = Uuid::now_v7();
        let bytes = id.as_bytes();
        let short_hex = format!(
            "{:02X}{:02X}{:02X}{:02X}",
            bytes[12], bytes[13], bytes[14], bytes[15]
        );
        let order_number = format!("MP-{}-{}", now.format("%y%m%d"), short_hex);

        // Копеечная подсказка для ручной сверки СБП (1..=99 коп.), когда сумма > 0.
        let kopek_hint = if master.kopek_hint_enabled && total_kopeks.as_i64() > 0 {
            i32::from(bytes[15] % 99) + 1
        } else {
            0
        };

        let status = if prepay_kopeks.as_i64() > 0 {
            OrderStatus::AwaitingPayment
        } else {
            OrderStatus::New
        };

        let pickup_note = if delivery_method == DeliveryMethod::Pickup {
            let mut parts = Vec::new();
            if !master.pickup_address.trim().is_empty() {
                parts.push(master.pickup_address.trim().to_string());
            }
            if !master.pickup_schedule.trim().is_empty() {
                parts.push(master.pickup_schedule.trim().to_string());
            }
            if !master.pickup_contact.trim().is_empty() {
                parts.push(master.pickup_contact.trim().to_string());
            }
            parts.join(" · ")
        } else {
            String::new()
        };

        let client_display_name = {
            let trimmed = params.client_display_name.trim();
            if trimmed.is_empty() {
                "Клиент".to_string()
            } else {
                trimmed.chars().take(80).collect()
            }
        };

        let source_qr_code = match params.source_qr_code.map(|s| s.trim().to_ascii_lowercase()) {
            None => None,
            Some(s) if s.is_empty() => None,
            Some(s) if s.len() > 48 => {
                return Err(DomainError::Validation(
                    "Код источника QR не должен превышать 48 символов".into(),
                ));
            }
            Some(s) => Some(s),
        };

        let idempotency_key = match params.idempotency_key.map(|s| s.trim().to_string()) {
            None => None,
            Some(s) if s.is_empty() => None,
            Some(s) if s.len() > 128 => {
                return Err(DomainError::Validation(
                    "Заголовок Idempotency-Key не должен превышать 128 символов".into(),
                ));
            }
            Some(s) => Some(s),
        };

        let mut reference_photos = Vec::new();
        if params.reference_photos.len() > 5 {
            return Err(DomainError::Validation(
                "Можно прикрепить не более 5 фото-референсов к заявке".into(),
            ));
        }
        for raw in params.reference_photos {
            let trimmed = raw.trim().to_string();
            if trimmed.is_empty() {
                continue;
            }
            if !(trimmed.starts_with("/api/v1/media/") || trimmed.starts_with("https://"))
                || trimmed.len() > 512
            {
                return Err(DomainError::Validation(
                    "Некорректная ссылка на фото-референс".into(),
                ));
            }
            reference_photos.push(trimmed);
        }

        Ok(Self {
            id: OrderId(id),
            order_number,
            master_id: master.id,
            client_user_id: params.client_user_id,
            client_display_name,
            catalog_item_id: Some(item.id),
            item_title: item.title.clone(),
            item_category: item.category,
            item_kind,
            status,
            total_kopeks,
            prepay_kopeks,
            paid_kopeks: MoneyKopeks::new(0)?,
            kopek_hint,
            bonus_used_points: params.bonus_used_points,
            client_marked_paid: false,
            client_paid_at: None,
            delivery_method,
            delivery_address,
            delivery_tracking_number: String::new(),
            pickup_note,
            client_comment,
            handover_note: String::new(),
            reference_photos,
            payment_receipt_url: None,
            source_qr_code,
            idempotency_key,
            created_at: now,
            updated_at: now,
        })
    }

    pub fn remaining_kopeks(&self) -> i64 {
        (self.total_kopeks.as_i64() - self.paid_kopeks.as_i64()).max(0)
    }

    /// Клиент нажал «Я оплатил» (предоплату или остаток) с опциональным чеком (FR26).
    pub fn mark_client_paid(
        &mut self,
        receipt_url: Option<String>,
        now: DateTime<Utc>,
    ) -> Result<(), DomainError> {
        if self.status == OrderStatus::Cancelled {
            return Err(DomainError::Conflict(
                "Нельзя отметить оплату для отменённого заказа".into(),
            ));
        }
        if self.paid_kopeks.as_i64() >= self.total_kopeks.as_i64() && self.total_kopeks.as_i64() > 0 {
            return Err(DomainError::Conflict(
                "Оплата по этому заказу уже подтверждена в полном объёме".into(),
            ));
        }
        if let Some(raw) = receipt_url.map(|s| s.trim().to_string()).filter(|s| !s.is_empty()) {
            if !(raw.starts_with("/api/v1/media/") || raw.starts_with("https://")) || raw.len() > 512
            {
                return Err(DomainError::Validation(
                    "Некорректная ссылка на чек оплаты".into(),
                ));
            }
            self.payment_receipt_url = Some(raw);
        }
        self.client_marked_paid = true;
        self.client_paid_at = Some(now);
        if self.status == OrderStatus::New && self.total_kopeks.as_i64() > 0 {
            self.status = OrderStatus::AwaitingPayment;
        }
        self.updated_at = now;
        Ok(())
    }

    /// Мастер вручную подтверждает поступление предоплаты, полной оплаты или доплаты остатка
    /// (разрешено в любом не отменённом статусе, включая доплату после выдачи/завершения — FR27).
    pub fn confirm_payment(
        &mut self,
        amount_kopeks: MoneyKopeks,
        now: DateTime<Utc>,
    ) -> Result<(), DomainError> {
        if self.status == OrderStatus::Cancelled {
            return Err(DomainError::Conflict(
                "Нельзя подтвердить оплату для отменённого заказа".into(),
            ));
        }
        if amount_kopeks.as_i64() <= 0 {
            return Err(DomainError::Validation(
                "Сумма подтверждаемого платежа должна быть больше 0".into(),
            ));
        }
        let next_paid = i128::from(self.paid_kopeks.as_i64()) + i128::from(amount_kopeks.as_i64());
        if next_paid > i128::from(self.total_kopeks.as_i64()) {
            return Err(DomainError::Validation(
                "Подтверждённая сумма превышает остаток к оплате по заказу".into(),
            ));
        }
        let next_paid_i64 = i64::try_from(next_paid)
            .map_err(|_| DomainError::Validation("Сумма оплаты превышает допустимый предел".into()))?;
        self.paid_kopeks = MoneyKopeks::new(next_paid_i64)?;
        self.client_marked_paid = false;

        match self.item_kind {
            OrderKind::Item => {
                if matches!(self.status, OrderStatus::New | OrderStatus::AwaitingPayment) {
                    if self.paid_kopeks.as_i64() >= self.total_kopeks.as_i64() {
                        self.status = OrderStatus::InProgress;
                    } else if self.prepay_kopeks.as_i64() == 0
                        || self.paid_kopeks.as_i64() >= self.prepay_kopeks.as_i64()
                    {
                        self.status = OrderStatus::PaidPrepay;
                    }
                } else if self.status == OrderStatus::PaidPrepay
                    && self.paid_kopeks.as_i64() >= self.total_kopeks.as_i64()
                {
                    self.status = OrderStatus::InProgress;
                }
            }
            OrderKind::Service => {
                if matches!(self.status, OrderStatus::New | OrderStatus::AwaitingPayment)
                    && self.paid_kopeks.as_i64() >= self.prepay_kopeks.as_i64()
                {
                    self.status = OrderStatus::Confirmed;
                }
            }
        }

        self.updated_at = now;
        Ok(())
    }

    /// Мастер берёт изделие в работу (`item -> in_progress`) или подтверждает запись (`service -> confirmed`).
    /// Строгий инвариант: заказы с обязательной предоплатой (`awaiting_payment`) сначала требуют подтверждения предоплаты.
    pub fn advance_to_work(&mut self, now: DateTime<Utc>) -> Result<(), DomainError> {
        if self.status.is_terminal() {
            return Err(DomainError::Conflict(
                "Заказ уже завершён или отменён".into(),
            ));
        }
        match self.item_kind {
            OrderKind::Item => {
                if self.status == OrderStatus::PaidPrepay
                    || (self.status == OrderStatus::New && self.prepay_kopeks.as_i64() == 0)
                {
                    self.status = OrderStatus::InProgress;
                    self.updated_at = now;
                    Ok(())
                } else {
                    Err(DomainError::Conflict(
                        "Сначала подтвердите предоплату, затем переводите изделие в работу".into(),
                    ))
                }
            }
            OrderKind::Service => {
                if self.status == OrderStatus::New && self.prepay_kopeks.as_i64() == 0 {
                    self.status = OrderStatus::Confirmed;
                    self.updated_at = now;
                    Ok(())
                } else {
                    Err(DomainError::Conflict(
                        "Запись с предоплатой подтверждается после подтверждения оплаты".into(),
                    ))
                }
            }
        }
    }

    /// Мастер нажимает «Готов — оповестить клиента» (только для `item` из этапа `in_progress` или обновления `ready_handover`).
    pub fn notify_handover(
        &mut self,
        tracking_number: String,
        handover_note: String,
        now: DateTime<Utc>,
    ) -> Result<(), DomainError> {
        if self.item_kind != OrderKind::Item {
            return Err(DomainError::Validation(
                "Передача с трек-номером применяется только к изделиям; для услуг используйте завершение".into(),
            ));
        }
        if !matches!(
            self.status,
            OrderStatus::InProgress | OrderStatus::ReadyHandover
        ) {
            return Err(DomainError::Conflict(
                "Оповестить о готовности можно только после взятия заказа в работу".into(),
            ));
        }

        let tracking = tracking_number.trim().to_string();
        let note = handover_note.trim().to_string();
        if tracking.chars().count() > 80 {
            return Err(DomainError::Validation(
                "Трек-номер не должен превышать 80 символов".into(),
            ));
        }
        if note.chars().count() > 500 {
            return Err(DomainError::Validation(
                "Комментарий к передаче не должен превышать 500 символов".into(),
            ));
        }

        if matches!(self.delivery_method, DeliveryMethod::Cdek | DeliveryMethod::Post)
            && tracking.chars().count() < 4
        {
            return Err(DomainError::Validation(
                "Для СДЭК и Почты России укажите трек-номер отправления (от 4 символов)".into(),
            ));
        }

        self.delivery_tracking_number = tracking;
        self.handover_note = note;
        self.status = OrderStatus::ReadyHandover;
        self.updated_at = now;
        Ok(())
    }

    /// Мастер завершает заказ (`item`: Выдан / `service`: Проведён).
    pub fn complete(&mut self, now: DateTime<Utc>) -> Result<(), DomainError> {
        if self.status.is_terminal() {
            return Err(DomainError::Conflict(
                "Заказ уже завершён или отменён".into(),
            ));
        }
        let allowed = match self.item_kind {
            OrderKind::Item => self.status == OrderStatus::ReadyHandover,
            OrderKind::Service => {
                self.status == OrderStatus::Confirmed
                    || (self.status == OrderStatus::New && self.prepay_kopeks.as_i64() == 0)
            }
        };
        if !allowed {
            return Err(DomainError::Conflict(
                "Завершить заказ можно после подтверждения записи или оповещения о готовности".into(),
            ));
        }
        self.status = OrderStatus::Completed;
        self.updated_at = now;
        Ok(())
    }

    /// Отмена заказа мастером (до завершения).
    pub fn cancel(&mut self, now: DateTime<Utc>) -> Result<(), DomainError> {
        if self.status.is_terminal() {
            return Err(DomainError::Conflict(
                "Завершённый или уже отменённый заказ нельзя отменить".into(),
            ));
        }
        self.status = OrderStatus::Cancelled;
        self.client_marked_paid = false;
        self.updated_at = now;
        Ok(())
    }

    /// Отмена заявки клиентом — разрешена только до подтверждения оплаты и взятия в работу.
    pub fn cancel_by_client(&mut self, now: DateTime<Utc>) -> Result<(), DomainError> {
        if self.status.is_terminal() {
            return Err(DomainError::Conflict(
                "Завершённый или уже отменённый заказ нельзя отменить".into(),
            ));
        }
        if self.paid_kopeks.as_i64() > 0
            || !matches!(self.status, OrderStatus::New | OrderStatus::AwaitingPayment)
        {
            return Err(DomainError::Conflict(
                "Отменить оплаченный заказ или заказ в работе может только мастер".into(),
            ));
        }
        self.status = OrderStatus::Cancelled;
        self.client_marked_paid = false;
        self.updated_at = now;
        Ok(())
    }
}

#[async_trait]
pub trait OrderRepo: Send + Sync {
    async fn find_by_idempotency_key(
        &self,
        client_user_id: UserId,
        key: &str,
    ) -> Result<Option<OrderView>, DomainError>;

    async fn insert_order(&self, order: &Order) -> Result<OrderView, DomainError>;

    /// Строго тенантный поиск заказа мастера (`WHERE id = $1 AND master_id = $2`).
    async fn find_for_master(
        &self,
        master_id: MasterId,
        order_id: OrderId,
    ) -> Result<Option<OrderView>, DomainError>;

    /// Строго клиентский поиск заказа (`WHERE id = $1 AND client_user_id = $2`).
    async fn find_for_client(
        &self,
        client_user_id: UserId,
        order_id: OrderId,
    ) -> Result<Option<OrderView>, DomainError>;

    async fn update_order_for_master(
        &self,
        master_id: MasterId,
        expected_updated_at: DateTime<Utc>,
        order: &Order,
    ) -> Result<OrderView, DomainError>;

    async fn update_order_for_client(
        &self,
        client_user_id: UserId,
        expected_updated_at: DateTime<Utc>,
        order: &Order,
    ) -> Result<OrderView, DomainError>;

    async fn list_for_master(
        &self,
        master_id: MasterId,
        status: Option<OrderStatus>,
        payment_state: Option<&str>,
        search_query: Option<&str>,
        min_kopeks: Option<i64>,
        max_kopeks: Option<i64>,
        date_from: Option<DateTime<Utc>>,
        date_to: Option<DateTime<Utc>>,
        cursor: Option<OrderCursor>,
        limit: i64,
    ) -> Result<OrderListPage, DomainError>;

    async fn list_for_client(
        &self,
        client_user_id: UserId,
        cursor: Option<OrderCursor>,
        limit: i64,
    ) -> Result<OrderListPage, DomainError>;
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::showcase::PrepayMode;
    use crate::Slug;

    fn sample_master() -> MasterProfile {
        let now = Utc::now();
        MasterProfile {
            id: MasterId(Uuid::now_v7()),
            user_id: UserId(Uuid::now_v7()),
            slug: Slug::parse("anna-ceramics").unwrap(),
            display_name: "Мастерская Анны".into(),
            specialty: "Керамика".into(),
            bio: String::new(),
            city: "Москва".into(),
            avatar_url: None,
            is_indexed: true,
            is_published: true,
            is_blocked: false,
            payment_sbp_phone: Some("+7 999 111-22-33".into()),
            payment_card_hint: None,
            payment_qr_url: None,
            payment_link: None,
            payment_note: String::new(),
            kopek_hint_enabled: true,
            pickup_enabled: true,
            pickup_address: "ул. Покровка, 14".into(),
            pickup_schedule: "Вт–Сб 12:00–20:00".into(),
            pickup_contact: "+7 999 111-22-33".into(),
            delivery_cdek_enabled: true,
            delivery_post_enabled: false,
            bonus_enabled: true,
            bonus_welcome_points: 200,
            bonus_percent: 5,
            bonus_max_redeem_percent: 30,
            require_client_email: false,
            created_at: now,
            updated_at: now,
        }
    }

    fn sample_item(master_id: MasterId, category: ItemCategory, prepay_mode: PrepayMode, prepay_value: i64) -> CatalogItem {
        let now = Utc::now();
        CatalogItem {
            id: Uuid::now_v7(),
            master_id,
            category,
            title: "Чайный сервиз".into(),
            description: String::new(),
            price_kopeks: MoneyKopeks::new(1_000_000).unwrap(),
            prepay_mode,
            prepay_value,
            duration_label: String::new(),
            photos: vec![],
            is_active: true,
            sort_order: 0,
            created_at: now,
            updated_at: now,
        }
    }

    #[test]
    fn item_order_lifecycle_with_prepay_remainder_and_cdek_tracking() {
        let now = Utc::now();
        let master = sample_master();
        let item = sample_item(master.id, ItemCategory::Custom, PrepayMode::Percent, 30);

        // СДЭК требует адрес доставки
        assert!(Order::create(
            &master,
            &item,
            CreateOrderParams {
                client_user_id: UserId(Uuid::now_v7()),
                client_display_name: "Иван".into(),
                delivery_method: DeliveryMethod::Cdek,
                delivery_address: "".into(),
                client_comment: String::new(),
                reference_photos: vec![],
                bonus_used_points: 0,
                source_qr_code: Some("fair-18".into()),
                idempotency_key: Some("k1".into()),
            },
            now
        )
        .is_err());

        let mut order = Order::create(
            &master,
            &item,
            CreateOrderParams {
                client_user_id: UserId(Uuid::now_v7()),
                client_display_name: "Иван".into(),
                delivery_method: DeliveryMethod::Cdek,
                delivery_address: "Москва, ПВЗ СДЭК ул. Мясницкая 24".into(),
                client_comment: "Тёмная глазурь".into(),
                reference_photos: vec![],
                bonus_used_points: 0,
                source_qr_code: Some("fair-18".into()),
                idempotency_key: Some("k1".into()),
            },
            now,
        )
        .unwrap();

        assert_eq!(order.status, OrderStatus::AwaitingPayment);
        assert_eq!(order.prepay_kopeks.as_i64(), 300_000);
        assert!((1..=99).contains(&order.kopek_hint));

        // Клиент отметил оплату
        order.mark_client_paid(None, now).unwrap();
        assert!(order.client_marked_paid);

        // Мастер подтвердил предоплату 3000 ₽
        order.confirm_payment(MoneyKopeks::new(300_000).unwrap(), now).unwrap();
        assert_eq!(order.status, OrderStatus::PaidPrepay);
        assert_eq!(order.remaining_kopeks(), 700_000);

        // Мастер взял в работу
        order.advance_to_work(now).unwrap();
        assert_eq!(order.status, OrderStatus::InProgress);

        // Мастер подтвердил доплату остатка 7000 ₽
        order.confirm_payment(MoneyKopeks::new(700_000).unwrap(), now).unwrap();
        assert_eq!(order.remaining_kopeks(), 0);
        assert_eq!(order.status, OrderStatus::InProgress);

        // Для СДЭК без трек-номера передача отклоняется
        assert!(order.notify_handover("".into(), "Отправлено".into(), now).is_err());

        // С трек-номером -> ReadyHandover -> Completed
        order
            .notify_handover("CDEK-149283746".into(), "Упаковано в пупырку".into(), now)
            .unwrap();
        assert_eq!(order.status, OrderStatus::ReadyHandover);

        order.complete(now).unwrap();
        assert_eq!(order.status, OrderStatus::Completed);
        assert!(order.cancel(now).is_err());
    }

    #[test]
    fn service_order_uses_service_state_machine() {
        let now = Utc::now();
        let master = sample_master();
        let item = sample_item(master.id, ItemCategory::Workshop, PrepayMode::Fixed, 150_000);

        let mut order = Order::create(
            &master,
            &item,
            CreateOrderParams {
                client_user_id: UserId(Uuid::now_v7()),
                client_display_name: "Елена".into(),
                delivery_method: DeliveryMethod::Pickup,
                delivery_address: String::new(),
                client_comment: "Суббота 14:00".into(),
                reference_photos: vec![],
                bonus_used_points: 0,
                source_qr_code: None,
                idempotency_key: None,
            },
            now,
        )
        .unwrap();

        assert_eq!(order.item_kind, OrderKind::Service);
        assert_eq!(order.status, OrderStatus::AwaitingPayment);

        order.confirm_payment(MoneyKopeks::new(150_000).unwrap(), now).unwrap();
        assert_eq!(order.status, OrderStatus::Confirmed);
        assert!(order.notify_handover("12345".into(), String::new(), now).is_err());

        order.complete(now).unwrap();
        assert_eq!(order.status, OrderStatus::Completed);
    }
}
