use crate::postgres::crm::apply_bonus_in_tx;
use async_trait::async_trait;
use chrono::{DateTime, Utc};
use master_platform_domain::orders::{
    DeliveryMethod, Order, OrderCursor, OrderKind, OrderListPage, OrderMasterContext, OrderRepo,
    OrderStatus, OrderView,
};
use master_platform_domain::showcase::ItemCategory;
use master_platform_domain::{DomainError, MasterId, MoneyKopeks, OrderId, UserId};
use sqlx::{PgPool, Row};
use uuid::Uuid;

pub struct PgOrderRepo {
    pool: PgPool,
}

impl PgOrderRepo {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

fn db_err(op: &'static str, err: &sqlx::Error) -> DomainError {
    if let sqlx::Error::Database(db) = err {
        tracing::error!(op = op, sql_state = ?db.code(), "database error");
        if db.code().as_deref() == Some("23505") {
            return DomainError::Conflict("Запись с таким ключом уже существует".into());
        }
    } else {
        tracing::error!(op = op, "database driver error");
    }
    DomainError::Internal("Ошибка сохранения данных заказа".into())
}

const ORDER_VIEW_SELECT: &str = r#"
SELECT
    o.id, o.order_number, o.master_id, o.client_user_id, o.client_display_name,
    o.catalog_item_id, o.item_title, o.item_category, o.item_kind, o.status,
    o.total_kopeks, o.prepay_kopeks, o.paid_kopeks, o.kopek_hint, o.bonus_used_points,
    o.client_marked_paid, o.client_paid_at, o.delivery_method, o.delivery_address,
    o.delivery_tracking_number, o.pickup_note, o.client_comment, o.handover_note,
    o.reference_photos, o.payment_receipt_url,
    o.source_qr_code, o.idempotency_key, o.created_at, o.updated_at,
    m.user_id AS master_user_id, m.slug AS master_slug, m.display_name AS master_display_name,
    m.payment_sbp_phone, m.payment_card_hint, m.payment_qr_url, m.payment_link, m.payment_note,
    m.pickup_address, m.pickup_schedule, m.pickup_contact
FROM orders o
JOIN masters m ON m.id = o.master_id
"#;

fn row_to_order_view(row: &sqlx::postgres::PgRow) -> Result<OrderView, DomainError> {
    let category_str: String = row.get("item_category");
    let kind_str: String = row.get("item_kind");
    let status_str: String = row.get("status");
    let delivery_str: String = row.get("delivery_method");

    let ref_photos_val: serde_json::Value = row.get("reference_photos");
    let reference_photos: Vec<String> =
        serde_json::from_value(ref_photos_val).unwrap_or_default();

    let order = Order {
        id: OrderId(row.get("id")),
        order_number: row.get("order_number"),
        master_id: MasterId(row.get("master_id")),
        client_user_id: UserId(row.get("client_user_id")),
        client_display_name: row.get("client_display_name"),
        catalog_item_id: row.get("catalog_item_id"),
        item_title: row.get("item_title"),
        item_category: ItemCategory::parse(&category_str)?,
        item_kind: OrderKind::parse(&kind_str)?,
        status: OrderStatus::parse(&status_str)?,
        total_kopeks: MoneyKopeks::new(row.get("total_kopeks"))?,
        prepay_kopeks: MoneyKopeks::new(row.get("prepay_kopeks"))?,
        paid_kopeks: MoneyKopeks::new(row.get("paid_kopeks"))?,
        kopek_hint: row.get("kopek_hint"),
        bonus_used_points: row.get("bonus_used_points"),
        client_marked_paid: row.get("client_marked_paid"),
        client_paid_at: row.get("client_paid_at"),
        delivery_method: DeliveryMethod::parse(&delivery_str)?,
        delivery_address: row.get("delivery_address"),
        delivery_tracking_number: row.get("delivery_tracking_number"),
        pickup_note: row.get("pickup_note"),
        client_comment: row.get("client_comment"),
        handover_note: row.get("handover_note"),
        reference_photos,
        payment_receipt_url: row.get("payment_receipt_url"),
        source_qr_code: row.get("source_qr_code"),
        idempotency_key: row.get("idempotency_key"),
        created_at: row.get("created_at"),
        updated_at: row.get("updated_at"),
    };

    let master_context = OrderMasterContext {
        master_user_id: UserId(row.get("master_user_id")),
        master_slug: row.get("master_slug"),
        master_display_name: row.get("master_display_name"),
        payment_sbp_phone: row.get("payment_sbp_phone"),
        payment_card_hint: row.get("payment_card_hint"),
        payment_qr_url: row.get("payment_qr_url"),
        payment_link: row.get("payment_link"),
        payment_note: row.get("payment_note"),
        pickup_address: row.get("pickup_address"),
        pickup_schedule: row.get("pickup_schedule"),
        pickup_contact: row.get("pickup_contact"),
    };

    Ok(OrderView {
        order,
        master_context,
    })
}

#[async_trait]
impl OrderRepo for PgOrderRepo {
    async fn find_by_idempotency_key(
        &self,
        client_user_id: UserId,
        key: &str,
    ) -> Result<Option<OrderView>, DomainError> {
        let sql = format!(
            "{ORDER_VIEW_SELECT} WHERE o.client_user_id = $1 AND o.idempotency_key = $2 LIMIT 1"
        );
        let row = sqlx::query(&sql)
            .bind(client_user_id.0)
            .bind(key)
            .fetch_optional(&self.pool)
            .await
            .map_err(|e| db_err("find_order_by_idempotency", &e))?;
        row.as_ref().map(row_to_order_view).transpose()
    }

    async fn insert_order(&self, order: &Order) -> Result<OrderView, DomainError> {
        let mut tx = self
            .pool
            .begin()
            .await
            .map_err(|e| db_err("begin_insert_order", &e))?;

        // Проверяем принадлежность QR-кода целевому мастеру: чужая метка из общей cookie не должна попадать в заказ.
        let validated_qr: Option<(Uuid, String, String, i32)> = match order.source_qr_code.as_deref()
        {
            Some(code) => sqlx::query(
                "SELECT id, code, label, welcome_bonus_points FROM qr_codes WHERE master_id = $1 AND code = $2",
            )
            .bind(order.master_id.0)
            .bind(code)
            .fetch_optional(&mut *tx)
            .await
            .map_err(|e| db_err("validate_order_qr_owner", &e))?
            .map(|r| {
                (
                    r.get::<Uuid, _>("id"),
                    r.get::<String, _>("code"),
                    r.get::<String, _>("label"),
                    r.get::<i32, _>("welcome_bonus_points"),
                )
            }),
            None => None,
        };
        let validated_qr_code: Option<String> = validated_qr.as_ref().map(|q| q.1.clone());

        // Ищем или создаём/склеиваем карточку клиента в изолированной CRM этого мастера.
        let verified_email: Option<String> = sqlx::query_scalar(
            "SELECT email FROM users WHERE id = $1 AND email_verified_at IS NOT NULL",
        )
        .bind(order.client_user_id.0)
        .fetch_optional(&mut *tx)
        .await
        .map_err(|e| db_err("fetch_client_verified_email", &e))?
        .flatten();

        let existing_client_id: Option<Uuid> = sqlx::query_scalar(
            "SELECT id FROM master_clients WHERE master_id = $1 AND user_id = $2 FOR UPDATE",
        )
        .bind(order.master_id.0)
        .bind(order.client_user_id.0)
        .fetch_optional(&mut *tx)
        .await
        .map_err(|e| db_err("find_crm_client_by_user", &e))?;

        let (client_id, is_new_crm_client) = if let Some(cid) = existing_client_id {
            (cid, false)
        } else if let Some(ref email) = verified_email {
            // Автоматическая склейка с офлайн-карточкой этого мастера по подтверждённой почте.
            let offline_id: Option<Uuid> = sqlx::query_scalar(
                "SELECT id FROM master_clients WHERE master_id = $1 AND user_id IS NULL AND lower(email) = lower($2) FOR UPDATE",
            )
            .bind(order.master_id.0)
            .bind(email)
            .fetch_optional(&mut *tx)
            .await
            .map_err(|e| db_err("find_offline_crm_client_by_email", &e))?;

            if let Some(oid) = offline_id {
                sqlx::query(
                    "UPDATE master_clients SET user_id = $3, updated_at = NOW() WHERE id = $1 AND master_id = $2",
                )
                .bind(oid)
                .bind(order.master_id.0)
                .bind(order.client_user_id.0)
                .execute(&mut *tx)
                .await
                .map_err(|e| db_err("merge_offline_crm_on_order", &e))?;
                (oid, false)
            } else {
                let new_cid = Uuid::now_v7();
                let qr_id = validated_qr.as_ref().map(|q| q.0);
                let qr_label = validated_qr
                    .as_ref()
                    .map(|q| q.2.as_str())
                    .unwrap_or("");
                sqlx::query(
                    r#"
                    INSERT INTO master_clients (
                        id, master_id, user_id, display_name, email, source_qr_id, source_label
                    ) VALUES ($1, $2, $3, $4, $5, $6, $7)
                    "#,
                )
                .bind(new_cid)
                .bind(order.master_id.0)
                .bind(order.client_user_id.0)
                .bind(&order.client_display_name)
                .bind(email)
                .bind(qr_id)
                .bind(qr_label)
                .execute(&mut *tx)
                .await
                .map_err(|e| db_err("insert_crm_client_on_order", &e))?;
                (new_cid, true)
            }
        } else {
            let new_cid = Uuid::now_v7();
            let qr_id = validated_qr.as_ref().map(|q| q.0);
            let qr_label = validated_qr
                .as_ref()
                .map(|q| q.2.as_str())
                .unwrap_or("");
            sqlx::query(
                r#"
                INSERT INTO master_clients (
                    id, master_id, user_id, display_name, email, source_qr_id, source_label
                ) VALUES ($1, $2, $3, $4, $5, $6, $7)
                "#,
            )
            .bind(new_cid)
            .bind(order.master_id.0)
            .bind(order.client_user_id.0)
            .bind(&order.client_display_name)
            .bind::<Option<&str>>(None)
            .bind(qr_id)
            .bind(qr_label)
            .execute(&mut *tx)
            .await
            .map_err(|e| db_err("insert_crm_client_no_email", &e))?;
            (new_cid, true)
        };

        // Если клиент запросил списание бонусов — проверяем и списываем из СУЩЕСТВУЮЩЕГО баланса до начисления приветственных.
        if order.bonus_used_points > 0 {
            let redeem_key = format!("redeem:order:{}", order.id.0);
            let reason = format!("Списание на заказ {}", order.order_number);
            apply_bonus_in_tx(
                &mut tx,
                order.master_id,
                client_id,
                None,
                -order.bonus_used_points,
                &reason,
                &redeem_key,
            )
            .await?;
        }

        // Подбираем уникальный копеечный хвост (1..=99) среди активных неоплаченных заказов этого мастера (FR23).
        let unique_kopek_hint = if order.kopek_hint > 0 {
            let used_hints: Vec<i32> = sqlx::query_scalar(
                r#"
                SELECT DISTINCT kopek_hint
                FROM orders
                WHERE master_id = $1
                  AND status NOT IN ('completed', 'cancelled')
                  AND paid_kopeks < total_kopeks
                  AND kopek_hint > 0
                "#,
            )
            .bind(order.master_id.0)
            .fetch_all(&mut *tx)
            .await
            .map_err(|e| db_err("select_active_kopek_hints", &e))?;

            let mut candidate = order.kopek_hint;
            for offset in 0..99 {
                let try_val = ((order.kopek_hint - 1 + offset) % 99) + 1;
                if !used_hints.contains(&try_val) {
                    candidate = try_val;
                    break;
                }
            }
            candidate
        } else {
            0
        };

        let ref_photos_json = serde_json::to_value(&order.reference_photos)
            .unwrap_or_else(|_| serde_json::json!([]));

        let insert_res = sqlx::query(
            r#"
            INSERT INTO orders (
                id, order_number, master_id, client_user_id, client_display_name,
                catalog_item_id, item_title, item_category, item_kind, status,
                total_kopeks, prepay_kopeks, paid_kopeks, kopek_hint, bonus_used_points,
                client_marked_paid, client_paid_at, delivery_method, delivery_address,
                delivery_tracking_number, pickup_note, client_comment, handover_note,
                reference_photos, payment_receipt_url,
                source_qr_code, idempotency_key, created_at, updated_at
            ) VALUES (
                $1, $2, $3, $4, $5,
                $6, $7, $8, $9, $10,
                $11, $12, $13, $14, $15,
                $16, $17, $18, $19,
                $20, $21, $22, $23,
                $24, $25,
                $26, $27, $28, $29
            )
            "#,
        )
        .bind(order.id.0)
        .bind(&order.order_number)
        .bind(order.master_id.0)
        .bind(order.client_user_id.0)
        .bind(&order.client_display_name)
        .bind(order.catalog_item_id)
        .bind(&order.item_title)
        .bind(order.item_category.as_str())
        .bind(order.item_kind.as_str())
        .bind(order.status.as_str())
        .bind(order.total_kopeks.as_i64())
        .bind(order.prepay_kopeks.as_i64())
        .bind(order.paid_kopeks.as_i64())
        .bind(unique_kopek_hint)
        .bind(order.bonus_used_points)
        .bind(order.client_marked_paid)
        .bind(order.client_paid_at)
        .bind(order.delivery_method.as_str())
        .bind(&order.delivery_address)
        .bind(&order.delivery_tracking_number)
        .bind(&order.pickup_note)
        .bind(&order.client_comment)
        .bind(&order.handover_note)
        .bind(ref_photos_json)
        .bind(&order.payment_receipt_url)
        .bind(&validated_qr_code)
        .bind(&order.idempotency_key)
        .bind(order.created_at)
        .bind(order.updated_at)
        .execute(&mut *tx)
        .await;

        if let Err(err) = insert_res {
            // При одновременном дублировании по Idempotency-Key возвращаем уже созданный заказ.
            if let sqlx::Error::Database(db) = &err {
                if db.code().as_deref() == Some("23505") {
                    if let Some(key) = order.idempotency_key.as_deref() {
                        let _ = tx.rollback().await;
                        if let Some(existing) =
                            self.find_by_idempotency_key(order.client_user_id, key).await?
                        {
                            return Ok(existing);
                        }
                    }
                }
            }
            return Err(db_err("insert_order", &err));
        }

        // Привязываем order_id в списании бонусов (если списывали) и обновляем статистику клиента в CRM.
        if order.bonus_used_points > 0 {
            let redeem_key = format!("redeem:order:{}", order.id.0);
            sqlx::query(
                "UPDATE bonus_ledger SET order_id = $1 WHERE idempotency_key = $2 AND master_id = $3",
            )
            .bind(order.id.0)
            .bind(redeem_key)
            .bind(order.master_id.0)
            .execute(&mut *tx)
            .await
            .map_err(|e| db_err("link_redeem_ledger_order", &e))?;
        }

        sqlx::query(
            r#"
            UPDATE master_clients
            SET orders_count = orders_count + 1,
                last_order_at = $3,
                updated_at = NOW()
            WHERE id = $1 AND master_id = $2
            "#,
        )
        .bind(client_id)
        .bind(order.master_id.0)
        .bind(order.created_at)
        .execute(&mut *tx)
        .await
        .map_err(|e| db_err("update_crm_client_order_count", &e))?;

        // При первом появлении клиента в CRM начисляем приветственные баллы мастера (на будущие покупки) и обновляем clients_count QR.
        if is_new_crm_client {
            if let Some((qr_id, _, _, _)) = &validated_qr {
                sqlx::query(
                    "UPDATE qr_codes SET clients_count = clients_count + 1 WHERE id = $1 AND master_id = $2",
                )
                .bind(qr_id)
                .bind(order.master_id.0)
                .execute(&mut *tx)
                .await
                .map_err(|e| db_err("increment_qr_clients_count", &e))?;
            }

            let master_bonus: (bool, i32) = sqlx::query_as(
                "SELECT bonus_enabled, bonus_welcome_points FROM masters WHERE id = $1",
            )
            .bind(order.master_id.0)
            .fetch_one(&mut *tx)
            .await
            .map_err(|e| db_err("fetch_master_welcome_bonus", &e))?;

            let qr_welcome = validated_qr.as_ref().map(|q| q.3).unwrap_or(0);
            let welcome_points = if master_bonus.0 {
                if qr_welcome > 0 {
                    qr_welcome
                } else {
                    master_bonus.1.max(0)
                }
            } else {
                0
            };

            if welcome_points > 0 {
                let welcome_key = format!("welcome:{}:{}", order.master_id.0, client_id);
                let reason = if validated_qr.is_some() {
                    "Приветственные баллы по QR-коду мастера"
                } else {
                    "Приветственные баллы мастера"
                };
                let _ = apply_bonus_in_tx(
                    &mut tx,
                    order.master_id,
                    client_id,
                    Some(order.id),
                    welcome_points,
                    reason,
                    &welcome_key,
                )
                .await?;
            }
        }

        // Инкрементируем счётчик заказов на QR-коде этого мастера.
        if let Some(qr_code) = validated_qr_code.as_deref() {
            sqlx::query(
                r#"
                UPDATE qr_codes
                SET orders_count = orders_count + 1
                WHERE master_id = $1 AND code = $2
                "#,
            )
            .bind(order.master_id.0)
            .bind(qr_code)
            .execute(&mut *tx)
            .await
            .map_err(|e| db_err("increment_qr_orders_count", &e))?;
        }

        let select_sql = format!("{ORDER_VIEW_SELECT} WHERE o.id = $1");
        let row = sqlx::query(&select_sql)
            .bind(order.id.0)
            .fetch_one(&mut *tx)
            .await
            .map_err(|e| db_err("fetch_inserted_order", &e))?;

        tx.commit()
            .await
            .map_err(|e| db_err("commit_insert_order", &e))?;

        row_to_order_view(&row)
    }

    async fn find_for_master(
        &self,
        master_id: MasterId,
        order_id: OrderId,
    ) -> Result<Option<OrderView>, DomainError> {
        let sql = format!("{ORDER_VIEW_SELECT} WHERE o.id = $1 AND o.master_id = $2");
        let row = sqlx::query(&sql)
            .bind(order_id.0)
            .bind(master_id.0)
            .fetch_optional(&self.pool)
            .await
            .map_err(|e| db_err("find_order_for_master", &e))?;
        row.as_ref().map(row_to_order_view).transpose()
    }

    async fn find_for_client(
        &self,
        client_user_id: UserId,
        order_id: OrderId,
    ) -> Result<Option<OrderView>, DomainError> {
        let sql = format!("{ORDER_VIEW_SELECT} WHERE o.id = $1 AND o.client_user_id = $2");
        let row = sqlx::query(&sql)
            .bind(order_id.0)
            .bind(client_user_id.0)
            .fetch_optional(&self.pool)
            .await
            .map_err(|e| db_err("find_order_for_client", &e))?;
        row.as_ref().map(row_to_order_view).transpose()
    }

    async fn update_order_for_master(
        &self,
        master_id: MasterId,
        expected_updated_at: DateTime<Utc>,
        order: &Order,
    ) -> Result<OrderView, DomainError> {
        let mut tx = self
            .pool
            .begin()
            .await
            .map_err(|e| db_err("begin_update_order_master", &e))?;

        let prev_row = sqlx::query(
            "SELECT status, paid_kopeks, bonus_used_points, client_user_id FROM orders WHERE id = $1 AND master_id = $2 FOR UPDATE",
        )
        .bind(order.id.0)
        .bind(master_id.0)
        .fetch_optional(&mut *tx)
        .await
        .map_err(|e| db_err("lock_order_for_master", &e))?;

        let Some(prev) = prev_row else {
            return Err(DomainError::Forbidden(
                "Недостаточно прав для изменения заказа".into(),
            ));
        };
        let prev_status: String = prev.get("status");
        let prev_paid: i64 = prev.get("paid_kopeks");
        let prev_bonus_used: i32 = prev.get("bonus_used_points");
        let client_user_id: Uuid = prev.get("client_user_id");

        let res = sqlx::query(
            r#"
            UPDATE orders
            SET status = $3,
                paid_kopeks = $4,
                client_marked_paid = $5,
                client_paid_at = $6,
                delivery_tracking_number = $7,
                handover_note = $8,
                updated_at = $9
            WHERE id = $1 AND master_id = $2 AND updated_at = $10
            "#,
        )
        .bind(order.id.0)
        .bind(master_id.0)
        .bind(order.status.as_str())
        .bind(order.paid_kopeks.as_i64())
        .bind(order.client_marked_paid)
        .bind(order.client_paid_at)
        .bind(&order.delivery_tracking_number)
        .bind(&order.handover_note)
        .bind(order.updated_at)
        .bind(expected_updated_at)
        .execute(&mut *tx)
        .await
        .map_err(|e| db_err("update_order_for_master", &e))?;

        if res.rows_affected() == 0 {
            return Err(DomainError::Conflict(
                "Заказ уже изменился параллельным запросом — обновите состояние".into(),
            ));
        }

        let client_id: Option<Uuid> = sqlx::query_scalar(
            "SELECT id FROM master_clients WHERE master_id = $1 AND user_id = $2",
        )
        .bind(master_id.0)
        .bind(client_user_id)
        .fetch_optional(&mut *tx)
        .await
        .map_err(|e| db_err("find_crm_client_on_update", &e))?;

        if let Some(cid) = client_id {
            let delta_paid = order.paid_kopeks.as_i64() - prev_paid;
            if delta_paid > 0 {
                sqlx::query(
                    "UPDATE master_clients SET total_spent_kopeks = total_spent_kopeks + $3, updated_at = NOW() WHERE id = $1 AND master_id = $2",
                )
                .bind(cid)
                .bind(master_id.0)
                .bind(delta_paid)
                .execute(&mut *tx)
                .await
                .map_err(|e| db_err("update_crm_total_spent", &e))?;
            }

            // Начисление бонусов за завершённый заказ — работает и при оплате до завершения,
            // и при доплате после завершения (FR27), строго доначисляя разницу по оплаченной сумме.
            if order.status == OrderStatus::Completed
                && (prev_status != "completed" || delta_paid > 0)
            {
                let master_bonus: (bool, i32) = sqlx::query_as(
                    "SELECT bonus_enabled, bonus_percent FROM masters WHERE id = $1",
                )
                .bind(master_id.0)
                .fetch_one(&mut *tx)
                .await
                .map_err(|e| db_err("fetch_master_bonus_percent", &e))?;

                if master_bonus.0 && master_bonus.1 > 0 && order.paid_kopeks.as_i64() > 0 {
                    let target_points_i128 =
                        (i128::from(order.paid_kopeks.as_i64()) * i128::from(master_bonus.1))
                            / 10_000;
                    if let Ok(target_points) = i32::try_from(target_points_i128) {
                        let already_awarded: i64 = sqlx::query_scalar(
                            r#"
                            SELECT COALESCE(SUM(delta_points), 0)
                            FROM bonus_ledger
                            WHERE master_id = $1
                              AND order_id = $2
                              AND delta_points > 0
                              AND idempotency_key LIKE 'order_complete:%'
                            "#,
                        )
                        .bind(master_id.0)
                        .bind(order.id.0)
                        .fetch_one(&mut *tx)
                        .await
                        .map_err(|e| db_err("sum_awarded_order_bonus", &e))?;

                        let delta_award = i64::from(target_points) - already_awarded;
                        if let Ok(award_i32) = i32::try_from(delta_award) {
                            if award_i32 > 0 {
                                let key = format!(
                                    "order_complete:{}:{}",
                                    order.id.0,
                                    order.paid_kopeks.as_i64()
                                );
                                let reason = format!("Начисление за заказ {}", order.order_number);
                                let _ = apply_bonus_in_tx(
                                    &mut tx,
                                    master_id,
                                    cid,
                                    Some(order.id),
                                    award_i32,
                                    &reason,
                                    &key,
                                )
                                .await?;
                            }
                        }
                    }
                }
            }

            if prev_status != "cancelled"
                && order.status == OrderStatus::Cancelled
                && prev_bonus_used > 0
            {
                let key = format!("refund:order:{}", order.id.0);
                let reason = format!("Возврат баллов за отменённый заказ {}", order.order_number);
                let _ = apply_bonus_in_tx(
                    &mut tx,
                    master_id,
                    cid,
                    Some(order.id),
                    prev_bonus_used,
                    &reason,
                    &key,
                )
                .await?;
            }
        }

        let select_sql = format!("{ORDER_VIEW_SELECT} WHERE o.id = $1 AND o.master_id = $2");
        let row = sqlx::query(&select_sql)
            .bind(order.id.0)
            .bind(master_id.0)
            .fetch_one(&mut *tx)
            .await
            .map_err(|e| db_err("fetch_updated_order_master", &e))?;

        tx.commit()
            .await
            .map_err(|e| db_err("commit_update_order_master", &e))?;

        row_to_order_view(&row)
    }

    async fn update_order_for_client(
        &self,
        client_user_id: UserId,
        expected_updated_at: DateTime<Utc>,
        order: &Order,
    ) -> Result<OrderView, DomainError> {
        let mut tx = self
            .pool
            .begin()
            .await
            .map_err(|e| db_err("begin_update_order_client", &e))?;

        let prev_row = sqlx::query(
            "SELECT status, master_id, bonus_used_points FROM orders WHERE id = $1 AND client_user_id = $2 FOR UPDATE",
        )
        .bind(order.id.0)
        .bind(client_user_id.0)
        .fetch_optional(&mut *tx)
        .await
        .map_err(|e| db_err("lock_order_for_client", &e))?;

        let Some(prev) = prev_row else {
            return Err(DomainError::Forbidden(
                "Недостаточно прав для изменения заказа".into(),
            ));
        };
        let prev_status: String = prev.get("status");
        let master_id = MasterId(prev.get("master_id"));
        let prev_bonus_used: i32 = prev.get("bonus_used_points");

        let res = sqlx::query(
            r#"
            UPDATE orders
            SET status = $3,
                client_marked_paid = $4,
                client_paid_at = $5,
                payment_receipt_url = $6,
                updated_at = $7
            WHERE id = $1 AND client_user_id = $2 AND updated_at = $8
            "#,
        )
        .bind(order.id.0)
        .bind(client_user_id.0)
        .bind(order.status.as_str())
        .bind(order.client_marked_paid)
        .bind(order.client_paid_at)
        .bind(&order.payment_receipt_url)
        .bind(order.updated_at)
        .bind(expected_updated_at)
        .execute(&mut *tx)
        .await
        .map_err(|e| db_err("update_order_for_client", &e))?;

        if res.rows_affected() == 0 {
            return Err(DomainError::Conflict(
                "Заказ уже изменился параллельным запросом — обновите состояние".into(),
            ));
        }

        if prev_status != "cancelled"
            && order.status == OrderStatus::Cancelled
            && prev_bonus_used > 0
        {
            let client_id: Option<Uuid> = sqlx::query_scalar(
                "SELECT id FROM master_clients WHERE master_id = $1 AND user_id = $2",
            )
            .bind(master_id.0)
            .bind(client_user_id.0)
            .fetch_optional(&mut *tx)
            .await
            .map_err(|e| db_err("find_crm_client_on_cancel", &e))?;

            if let Some(cid) = client_id {
                let key = format!("refund:order:{}", order.id.0);
                let reason = format!("Возврат баллов за отменённый заказ {}", order.order_number);
                let _ = apply_bonus_in_tx(
                    &mut tx,
                    master_id,
                    cid,
                    Some(order.id),
                    prev_bonus_used,
                    &reason,
                    &key,
                )
                .await?;
            }
        }

        let select_sql = format!("{ORDER_VIEW_SELECT} WHERE o.id = $1 AND o.client_user_id = $2");
        let row = sqlx::query(&select_sql)
            .bind(order.id.0)
            .bind(client_user_id.0)
            .fetch_one(&mut *tx)
            .await
            .map_err(|e| db_err("fetch_updated_order_client", &e))?;

        tx.commit()
            .await
            .map_err(|e| db_err("commit_update_order_client", &e))?;

        row_to_order_view(&row)
    }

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
    ) -> Result<OrderListPage, DomainError> {
        let fetch_limit = limit + 1;
        let status_str = status.map(|s| s.as_str().to_string());
        let payment_str = payment_state.map(str::to_string);
        let search_like = search_query.map(|q| {
            let escaped = q.replace('\\', "\\\\").replace('%', "\\%").replace('_', "\\_");
            format!("%{escaped}%")
        });
        let cursor_ts: Option<DateTime<Utc>> = cursor.map(|c| c.created_at);
        let cursor_id: Option<Uuid> = cursor.map(|c| c.id);

        let sql = format!(
            r#"{ORDER_VIEW_SELECT}
            WHERE o.master_id = $1
              AND ($2::text IS NULL OR o.status = $2)
              AND (
                $3::text IS NULL
                OR ($3 = 'unpaid' AND o.paid_kopeks = 0 AND o.total_kopeks > 0)
                OR ($3 = 'partial' AND o.paid_kopeks > 0 AND o.paid_kopeks < o.total_kopeks)
                OR ($3 = 'paid' AND o.paid_kopeks >= o.total_kopeks AND o.total_kopeks > 0)
                OR ($3 = 'not_required' AND o.total_kopeks = 0)
              )
              AND (
                $4::text IS NULL
                OR o.order_number ILIKE $4 ESCAPE '\'
                OR o.item_title ILIKE $4 ESCAPE '\'
                OR o.client_display_name ILIKE $4 ESCAPE '\'
              )
              AND ($5::bigint IS NULL OR o.total_kopeks >= $5)
              AND ($6::bigint IS NULL OR o.total_kopeks <= $6)
              AND ($7::timestamptz IS NULL OR o.created_at >= $7)
              AND ($8::timestamptz IS NULL OR o.created_at <= $8)
              AND ($9::timestamptz IS NULL OR (o.created_at, o.id) < ($9, $10))
            ORDER BY o.created_at DESC, o.id DESC
            LIMIT $11"#
        );

        let rows = sqlx::query(&sql)
            .bind(master_id.0)
            .bind(status_str)
            .bind(payment_str)
            .bind(search_like)
            .bind(min_kopeks)
            .bind(max_kopeks)
            .bind(date_from)
            .bind(date_to)
            .bind(cursor_ts)
            .bind(cursor_id)
            .bind(fetch_limit)
            .fetch_all(&self.pool)
            .await
            .map_err(|e| db_err("list_orders_for_master", &e))?;

        build_page(rows, limit as usize)
    }

    async fn list_for_client(
        &self,
        client_user_id: UserId,
        cursor: Option<OrderCursor>,
        limit: i64,
    ) -> Result<OrderListPage, DomainError> {
        let fetch_limit = limit + 1;
        let cursor_ts: Option<DateTime<Utc>> = cursor.map(|c| c.created_at);
        let cursor_id: Option<Uuid> = cursor.map(|c| c.id);

        let sql = format!(
            r#"{ORDER_VIEW_SELECT}
            WHERE o.client_user_id = $1
              AND ($2::timestamptz IS NULL OR (o.created_at, o.id) < ($2, $3))
            ORDER BY o.created_at DESC, o.id DESC
            LIMIT $4"#
        );

        let rows = sqlx::query(&sql)
            .bind(client_user_id.0)
            .bind(cursor_ts)
            .bind(cursor_id)
            .bind(fetch_limit)
            .fetch_all(&self.pool)
            .await
            .map_err(|e| db_err("list_orders_for_client", &e))?;

        build_page(rows, limit as usize)
    }
}

fn build_page(rows: Vec<sqlx::postgres::PgRow>, limit: usize) -> Result<OrderListPage, DomainError> {
    let has_more = rows.len() > limit;
    let take_count = rows.len().min(limit);
    let mut items = Vec::with_capacity(take_count);
    for row in rows.iter().take(take_count) {
        items.push(row_to_order_view(row)?);
    }
    let next_cursor = if has_more {
        items.last().map(|last| OrderCursor {
            created_at: last.order.created_at,
            id: last.order.id.0,
        })
    } else {
        None
    };
    Ok(OrderListPage { items, next_cursor })
}
