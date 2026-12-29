use async_trait::async_trait;
use chrono::{DateTime, Utc};
use master_platform_domain::crm::{
    AdjustBonusInput, BonusEntry, BonusLedgerPage, ClientMasterListPage, ClientMasterSummary,
    CreateManualClientInput, CrmCursor, CrmRepo, MasterClient, MasterClientPage, UpdateClientInput,
};
use master_platform_domain::{DomainError, MasterId, MoneyKopeks, OrderId, UserId};
use sqlx::{PgPool, Row};
use uuid::Uuid;

pub struct PgCrmRepo {
    pool: PgPool,
}

impl PgCrmRepo {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

fn db_err(op: &'static str, err: &sqlx::Error) -> DomainError {
    if let sqlx::Error::Database(db) = err {
        tracing::error!(op = op, sql_state = ?db.code(), "database error");
        if db.code().as_deref() == Some("23505") {
            return DomainError::Conflict("Клиент с таким контактом уже есть в базе".into());
        }
    } else {
        tracing::error!(op = op, "database driver error");
    }
    DomainError::Internal("Ошибка работы с базой клиентов".into())
}

fn row_to_client(row: &sqlx::postgres::PgRow) -> Result<MasterClient, DomainError> {
    Ok(MasterClient {
        id: row.get("id"),
        master_id: MasterId(row.get("master_id")),
        user_id: row.get::<Option<Uuid>, _>("user_id").map(UserId),
        display_name: row.get("display_name"),
        email: row.get("email"),
        phone: row.get("phone"),
        source_qr_id: row.get("source_qr_id"),
        source_label: row.get("source_label"),
        notes: row.get("notes"),
        bonus_balance: row.get("bonus_balance"),
        orders_count: row.get("orders_count"),
        total_spent_kopeks: MoneyKopeks::new(row.get("total_spent_kopeks"))?,
        last_order_at: row.get("last_order_at"),
        created_at: row.get("created_at"),
        updated_at: row.get("updated_at"),
    })
}

fn row_to_bonus_entry(row: &sqlx::postgres::PgRow) -> BonusEntry {
    BonusEntry {
        id: row.get("id"),
        master_id: MasterId(row.get("master_id")),
        client_id: row.get("client_id"),
        order_id: row.get::<Option<Uuid>, _>("order_id").map(OrderId),
        delta_points: row.get("delta_points"),
        balance_after: row.get("balance_after"),
        reason: row.get("reason"),
        idempotency_key: row.get("idempotency_key"),
        created_at: row.get("created_at"),
    }
}

/// Атомарная транзакционная запись в `bonus_ledger` с обновлением `master_clients.bonus_balance`.
/// Используется как из `PgCrmRepo`, так и из транзакций `PgOrderRepo`.
pub async fn apply_bonus_in_tx(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    master_id: MasterId,
    client_id: Uuid,
    order_id: Option<OrderId>,
    delta_points: i32,
    reason: &str,
    idempotency_key: &str,
) -> Result<(BonusEntry, Option<UserId>), DomainError> {
    if delta_points == 0 {
        return Err(DomainError::Validation(
            "Изменение бонусных баллов не может быть нулевым".into(),
        ));
    }

    // 1. Сначала блокируем строку клиента строго в пределах master_id (`FOR UPDATE`),
    // исключая гонку при параллельных повторах с тем же `idempotency_key`.
    let client_row = sqlx::query(
        r#"
        SELECT id, user_id, bonus_balance
        FROM master_clients
        WHERE id = $1 AND master_id = $2
        FOR UPDATE
        "#,
    )
    .bind(client_id)
    .bind(master_id.0)
    .fetch_optional(&mut **tx)
    .await
    .map_err(|e| db_err("lock_client_for_bonus", &e))?;

    let Some(row) = client_row else {
        return Err(DomainError::Forbidden(
            "Клиент не найден или принадлежит другому мастеру".into(),
        ));
    };

    let current_balance: i32 = row.get("bonus_balance");
    let linked_user_id: Option<UserId> = row.get::<Option<Uuid>, _>("user_id").map(UserId);

    // 2. Проверка идемпотентности под блокировкой строки клиента.
    let existing = sqlx::query(
        r#"
        SELECT id, master_id, client_id, order_id, delta_points, balance_after, reason, idempotency_key, created_at
        FROM bonus_ledger
        WHERE idempotency_key = $1 AND master_id = $2
        "#,
    )
    .bind(idempotency_key)
    .bind(master_id.0)
    .fetch_optional(&mut **tx)
    .await
    .map_err(|e| db_err("find_bonus_idempotency", &e))?;

    if let Some(existing_row) = existing {
        let entry = row_to_bonus_entry(&existing_row);
        if entry.client_id != client_id {
            return Err(DomainError::Conflict(
                "Ключ идемпотентности уже использован для другого клиента".into(),
            ));
        }
        return Ok((entry, linked_user_id));
    }
    let next_balance_i64 = i64::from(current_balance) + i64::from(delta_points);
    if next_balance_i64 < 0 {
        return Err(DomainError::Validation(
            "Недостаточно бонусных баллов мастера для списания".into(),
        ));
    }
    let next_balance = i32::try_from(next_balance_i64)
        .map_err(|_| DomainError::Validation("Бонусный баланс превышает допустимый предел".into()))?;

    sqlx::query(
        r#"
        UPDATE master_clients
        SET bonus_balance = $3, updated_at = NOW()
        WHERE id = $1 AND master_id = $2
        "#,
    )
    .bind(client_id)
    .bind(master_id.0)
    .bind(next_balance)
    .execute(&mut **tx)
    .await
    .map_err(|e| db_err("update_client_bonus_balance", &e))?;

    let entry_id = Uuid::now_v7();
    let inserted = sqlx::query(
        r#"
        INSERT INTO bonus_ledger (
            id, master_id, client_id, order_id, delta_points, balance_after, reason, idempotency_key
        ) VALUES ($1, $2, $3, $4, $5, $6, $7, $8)
        RETURNING id, master_id, client_id, order_id, delta_points, balance_after, reason, idempotency_key, created_at
        "#,
    )
    .bind(entry_id)
    .bind(master_id.0)
    .bind(client_id)
    .bind(order_id.map(|o| o.0))
    .bind(delta_points)
    .bind(next_balance)
    .bind(reason)
    .bind(idempotency_key)
    .fetch_one(&mut **tx)
    .await
    .map_err(|e| db_err("insert_bonus_ledger", &e))?;

    Ok((row_to_bonus_entry(&inserted), linked_user_id))
}

#[async_trait]
impl CrmRepo for PgCrmRepo {
    async fn list_clients(
        &self,
        master_id: MasterId,
        search_query: Option<&str>,
        source_qr_id: Option<Uuid>,
        cursor: Option<CrmCursor>,
        limit: i64,
    ) -> Result<MasterClientPage, DomainError> {
        let fetch_limit = limit + 1;
        let search_like = search_query.map(|q| {
            let escaped = q.replace('\\', "\\\\").replace('%', "\\%").replace('_', "\\_");
            format!("%{escaped}%")
        });
        let cursor_ts: Option<DateTime<Utc>> = cursor.map(|c| c.created_at);
        let cursor_id: Option<Uuid> = cursor.map(|c| c.id);

        let rows = sqlx::query(
            r#"
            SELECT id, master_id, user_id, display_name, email, phone,
                   source_qr_id, source_label, notes, bonus_balance,
                   orders_count, total_spent_kopeks, last_order_at, created_at, updated_at
            FROM master_clients
            WHERE master_id = $1
              AND ($2::uuid IS NULL OR source_qr_id = $2)
              AND (
                $3::text IS NULL
                OR display_name ILIKE $3 ESCAPE '\'
                OR COALESCE(email, '') ILIKE $3 ESCAPE '\'
                OR COALESCE(phone, '') ILIKE $3 ESCAPE '\'
                OR source_label ILIKE $3 ESCAPE '\'
                OR notes ILIKE $3 ESCAPE '\'
              )
              AND ($4::timestamptz IS NULL OR (created_at, id) < ($4, $5))
            ORDER BY created_at DESC, id DESC
            LIMIT $6
            "#,
        )
        .bind(master_id.0)
        .bind(source_qr_id)
        .bind(search_like)
        .bind(cursor_ts)
        .bind(cursor_id)
        .bind(fetch_limit)
        .fetch_all(&self.pool)
        .await
        .map_err(|e| db_err("list_master_clients", &e))?;

        let has_more = rows.len() > limit as usize;
        let take_n = rows.len().min(limit as usize);
        let mut items = Vec::with_capacity(take_n);
        for row in rows.iter().take(take_n) {
            items.push(row_to_client(row)?);
        }
        let next_cursor = if has_more {
            items.last().map(|last| CrmCursor {
                created_at: last.created_at,
                id: last.id,
            })
        } else {
            None
        };
        Ok(MasterClientPage { items, next_cursor })
    }

    async fn find_client_for_master(
        &self,
        master_id: MasterId,
        client_id: Uuid,
    ) -> Result<Option<MasterClient>, DomainError> {
        let row = sqlx::query(
            r#"
            SELECT id, master_id, user_id, display_name, email, phone,
                   source_qr_id, source_label, notes, bonus_balance,
                   orders_count, total_spent_kopeks, last_order_at, created_at, updated_at
            FROM master_clients
            WHERE id = $1 AND master_id = $2
            "#,
        )
        .bind(client_id)
        .bind(master_id.0)
        .fetch_optional(&self.pool)
        .await
        .map_err(|e| db_err("find_client_for_master", &e))?;
        row.as_ref().map(row_to_client).transpose()
    }

    async fn create_manual_client(
        &self,
        master_id: MasterId,
        input: &CreateManualClientInput,
    ) -> Result<MasterClient, DomainError> {
        let mut tx = self
            .pool
            .begin()
            .await
            .map_err(|e| db_err("begin_create_manual_client", &e))?;

        let (source_qr_id, source_label) = match input.source_qr_id {
            Some(qr_id) => {
                let label: Option<String> = sqlx::query_scalar(
                    "SELECT label FROM qr_codes WHERE id = $1 AND master_id = $2",
                )
                .bind(qr_id)
                .bind(master_id.0)
                .fetch_optional(&mut *tx)
                .await
                .map_err(|e| db_err("lookup_manual_client_qr", &e))?;
                let Some(lbl) = label else {
                    return Err(DomainError::Forbidden(
                        "Указанный QR-код не принадлежит вашему профилю".into(),
                    ));
                };
                (Some(qr_id), lbl)
            }
            None => (None, String::new()),
        };

        // Если email уже принадлежит зарегистрированному пользователю, сразу связываем карточку.
        let matched_user_id: Option<Uuid> = match input.email.as_deref() {
            Some(email) => sqlx::query_scalar(
                "SELECT id FROM users WHERE lower(email) = lower($1) AND email_verified_at IS NOT NULL LIMIT 1",
            )
            .bind(email)
            .fetch_optional(&mut *tx)
            .await
            .map_err(|e| db_err("match_existing_user_by_email", &e))?,
            None => None,
        };

        let id = Uuid::now_v7();
        let row = sqlx::query(
            r#"
            INSERT INTO master_clients (
                id, master_id, user_id, display_name, email, phone, source_qr_id, source_label, notes
            ) VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9)
            RETURNING id, master_id, user_id, display_name, email, phone,
                      source_qr_id, source_label, notes, bonus_balance,
                      orders_count, total_spent_kopeks, last_order_at, created_at, updated_at
            "#,
        )
        .bind(id)
        .bind(master_id.0)
        .bind(matched_user_id)
        .bind(&input.display_name)
        .bind(&input.email)
        .bind(&input.phone)
        .bind(source_qr_id)
        .bind(&source_label)
        .bind(&input.notes)
        .fetch_one(&mut *tx)
        .await
        .map_err(|e| db_err("insert_manual_client", &e))?;

        if let Some(qr_id) = source_qr_id {
            sqlx::query(
                "UPDATE qr_codes SET clients_count = clients_count + 1 WHERE id = $1 AND master_id = $2",
            )
            .bind(qr_id)
            .bind(master_id.0)
            .execute(&mut *tx)
            .await
            .map_err(|e| db_err("inc_qr_clients_manual", &e))?;
        }

        tx.commit()
            .await
            .map_err(|e| db_err("commit_create_manual_client", &e))?;

        row_to_client(&row)
    }

    async fn update_client(
        &self,
        master_id: MasterId,
        client_id: Uuid,
        input: &UpdateClientInput,
    ) -> Result<MasterClient, DomainError> {
        let row = sqlx::query(
            r#"
            UPDATE master_clients
            SET display_name = $3,
                phone = $4,
                notes = $5,
                updated_at = NOW()
            WHERE id = $1 AND master_id = $2
            RETURNING id, master_id, user_id, display_name, email, phone,
                      source_qr_id, source_label, notes, bonus_balance,
                      orders_count, total_spent_kopeks, last_order_at, created_at, updated_at
            "#,
        )
        .bind(client_id)
        .bind(master_id.0)
        .bind(&input.display_name)
        .bind(&input.phone)
        .bind(&input.notes)
        .fetch_optional(&self.pool)
        .await
        .map_err(|e| db_err("update_master_client", &e))?;

        let Some(r) = row else {
            return Err(DomainError::Forbidden(
                "Клиент не найден или принадлежит другому мастеру".into(),
            ));
        };
        row_to_client(&r)
    }

    async fn list_bonus_ledger(
        &self,
        master_id: MasterId,
        client_id: Uuid,
        cursor: Option<CrmCursor>,
        limit: i64,
    ) -> Result<BonusLedgerPage, DomainError> {
        let fetch_limit = limit + 1;
        let cursor_ts: Option<DateTime<Utc>> = cursor.map(|c| c.created_at);
        let cursor_id: Option<Uuid> = cursor.map(|c| c.id);

        let rows = sqlx::query(
            r#"
            SELECT id, master_id, client_id, order_id, delta_points, balance_after,
                   reason, idempotency_key, created_at
            FROM bonus_ledger
            WHERE master_id = $1
              AND client_id = $2
              AND ($3::timestamptz IS NULL OR (created_at, id) < ($3, $4))
            ORDER BY created_at DESC, id DESC
            LIMIT $5
            "#,
        )
        .bind(master_id.0)
        .bind(client_id)
        .bind(cursor_ts)
        .bind(cursor_id)
        .bind(fetch_limit)
        .fetch_all(&self.pool)
        .await
        .map_err(|e| db_err("list_bonus_ledger", &e))?;

        let has_more = rows.len() > limit as usize;
        let take_n = rows.len().min(limit as usize);
        let items: Vec<BonusEntry> = rows.iter().take(take_n).map(row_to_bonus_entry).collect();
        let next_cursor = if has_more {
            items.last().map(|last| CrmCursor {
                created_at: last.created_at,
                id: last.id,
            })
        } else {
            None
        };
        Ok(BonusLedgerPage { items, next_cursor })
    }

    async fn adjust_bonus_atomic(
        &self,
        master_id: MasterId,
        input: &AdjustBonusInput,
    ) -> Result<(BonusEntry, Option<UserId>), DomainError> {
        let mut tx = self
            .pool
            .begin()
            .await
            .map_err(|e| db_err("begin_adjust_bonus", &e))?;

        let result = apply_bonus_in_tx(
            &mut tx,
            master_id,
            input.client_id,
            input.order_id,
            input.delta_points,
            &input.reason,
            &input.idempotency_key,
        )
        .await?;

        tx.commit()
            .await
            .map_err(|e| db_err("commit_adjust_bonus", &e))?;

        Ok(result)
    }

    async fn list_clients_batch_for_export(
        &self,
        master_id: MasterId,
        cursor: Option<CrmCursor>,
        limit: i64,
    ) -> Result<MasterClientPage, DomainError> {
        self.list_clients(master_id, None, None, cursor, limit).await
    }

    async fn list_masters_for_client(
        &self,
        client_user_id: UserId,
        cursor: Option<CrmCursor>,
        limit: i64,
    ) -> Result<ClientMasterListPage, DomainError> {
        let fetch_limit = limit + 1;
        let cursor_ts: Option<DateTime<Utc>> = cursor.map(|c| c.created_at);
        let cursor_id: Option<Uuid> = cursor.map(|c| c.id);

        let rows = sqlx::query(
            r#"
            SELECT
                c.id AS client_id,
                c.master_id,
                m.slug AS master_slug,
                m.display_name AS master_display_name,
                m.specialty AS master_specialty,
                m.city AS master_city,
                m.avatar_url AS master_avatar_url,
                m.bonus_enabled,
                m.bonus_max_redeem_percent,
                c.bonus_balance,
                c.orders_count,
                c.total_spent_kopeks,
                c.source_label,
                c.last_order_at,
                c.created_at
            FROM master_clients c
            JOIN masters m ON m.id = c.master_id
            WHERE c.user_id = $1
              AND m.is_blocked = FALSE
              AND ($2::timestamptz IS NULL OR (c.created_at, c.id) < ($2, $3))
            ORDER BY c.created_at DESC, c.id DESC
            LIMIT $4
            "#,
        )
        .bind(client_user_id.0)
        .bind(cursor_ts)
        .bind(cursor_id)
        .bind(fetch_limit)
        .fetch_all(&self.pool)
        .await
        .map_err(|e| db_err("list_masters_for_client", &e))?;

        let has_more = rows.len() > limit as usize;
        let take_n = rows.len().min(limit as usize);
        let mut items = Vec::with_capacity(take_n);
        for row in rows.iter().take(take_n) {
            items.push(ClientMasterSummary {
                client_id: row.get("client_id"),
                master_id: MasterId(row.get("master_id")),
                master_slug: row.get("master_slug"),
                master_display_name: row.get("master_display_name"),
                master_specialty: row.get("master_specialty"),
                master_city: row.get("master_city"),
                master_avatar_url: row.get("master_avatar_url"),
                bonus_enabled: row.get("bonus_enabled"),
                bonus_max_redeem_percent: row.get("bonus_max_redeem_percent"),
                bonus_balance: row.get("bonus_balance"),
                orders_count: row.get("orders_count"),
                total_spent_kopeks: MoneyKopeks::new(row.get("total_spent_kopeks"))?,
                source_label: row.get("source_label"),
                last_order_at: row.get("last_order_at"),
                created_at: row.get("created_at"),
            });
        }
        let next_cursor = if has_more {
            items.last().map(|last| CrmCursor {
                created_at: last.created_at,
                id: last.client_id,
            })
        } else {
            None
        };
        Ok(ClientMasterListPage { items, next_cursor })
    }

    async fn merge_offline_by_email(
        &self,
        user_id: UserId,
        email: &str,
    ) -> Result<u64, DomainError> {
        let mut tx = self
            .pool
            .begin()
            .await
            .map_err(|e| db_err("begin_merge_offline", &e))?;

        // 1. Привязываем офлайн-карточки там, где у пользователя ещё нет онлайн-карточки у этого мастера.
        let attached = sqlx::query(
            r#"
            UPDATE master_clients c
            SET user_id = $1,
                updated_at = NOW()
            WHERE c.user_id IS NULL
              AND lower(c.email) = lower($2)
              AND NOT EXISTS (
                SELECT 1 FROM master_clients existing
                WHERE existing.master_id = c.master_id AND existing.user_id = $1
              )
            "#,
        )
        .bind(user_id.0)
        .bind(email)
        .execute(&mut *tx)
        .await
        .map_err(|e| db_err("merge_offline_attach", &e))?
        .rows_affected();

        // 2. Склеиваем оставшиеся пары (онлайн-карточка + офлайн-карточка одного мастера) в одной транзакции.
        let pairs: Vec<(Uuid, Uuid, Uuid)> = sqlx::query_as(
            r#"
            SELECT offline.id, online.id, offline.master_id
            FROM master_clients offline
            JOIN master_clients online
              ON online.master_id = offline.master_id
             AND online.user_id = $1
            WHERE offline.user_id IS NULL
              AND lower(offline.email) = lower($2)
            FOR UPDATE OF offline, online
            "#,
        )
        .bind(user_id.0)
        .bind(email)
        .fetch_all(&mut *tx)
        .await
        .map_err(|e| db_err("find_duplicate_offline_cards", &e))?;

        let mut merged_count = attached;
        for (offline_id, online_id, master_id) in pairs {
            sqlx::query(
                r#"
                UPDATE bonus_ledger
                SET client_id = $3
                WHERE master_id = $1 AND client_id = $2
                "#,
            )
            .bind(master_id)
            .bind(offline_id)
            .bind(online_id)
            .execute(&mut *tx)
            .await
            .map_err(|e| db_err("reassign_merged_bonus_ledger", &e))?;

            sqlx::query(
                r#"
                UPDATE master_clients online
                SET phone = COALESCE(online.phone, offline.phone),
                    source_qr_id = COALESCE(online.source_qr_id, offline.source_qr_id),
                    source_label = CASE WHEN online.source_label = '' THEN offline.source_label ELSE online.source_label END,
                    notes = trim(both E'\n' from concat_ws(E'\n', NULLIF(online.notes, ''), NULLIF(offline.notes, ''))),
                    bonus_balance = online.bonus_balance + offline.bonus_balance,
                    orders_count = online.orders_count + offline.orders_count,
                    total_spent_kopeks = online.total_spent_kopeks + offline.total_spent_kopeks,
                    last_order_at = GREATEST(online.last_order_at, offline.last_order_at),
                    updated_at = NOW()
                FROM master_clients offline
                WHERE online.id = $2
                  AND online.master_id = $1
                  AND offline.id = $3
                  AND offline.master_id = $1
                "#,
            )
            .bind(master_id)
            .bind(online_id)
            .bind(offline_id)
            .execute(&mut *tx)
            .await
            .map_err(|e| db_err("merge_offline_fields", &e))?;

            sqlx::query("DELETE FROM master_clients WHERE id = $1 AND master_id = $2")
                .bind(offline_id)
                .bind(master_id)
                .execute(&mut *tx)
                .await
                .map_err(|e| db_err("delete_merged_offline_card", &e))?;

            merged_count += 1;
        }

        // 3. Дозаполняем подтверждённый email на онлайн-карточках пользователя, где email был пуст (без конфликта уникальности).
        sqlx::query(
            r#"
            UPDATE master_clients c
            SET email = lower($2), updated_at = NOW()
            WHERE c.user_id = $1
              AND (c.email IS NULL OR c.email = '')
              AND NOT EXISTS (
                SELECT 1 FROM master_clients dup
                WHERE dup.master_id = c.master_id
                  AND lower(dup.email) = lower($2)
                  AND dup.id <> c.id
              )
            "#,
        )
        .bind(user_id.0)
        .bind(email)
        .execute(&mut *tx)
        .await
        .map_err(|e| db_err("backfill_online_client_email", &e))?;

        tx.commit()
            .await
            .map_err(|e| db_err("commit_merge_offline", &e))?;

        Ok(merged_count)
    }
}
