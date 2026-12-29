use async_trait::async_trait;
use master_platform_domain::ports::MasterLookupPort;
use master_platform_domain::showcase::{
    CatalogItem, ItemCategory, MasterProfile, PrepayMode, ShowcaseRepo, UpsertCatalogItemInput,
    UpsertMasterProfileInput,
};
use master_platform_domain::{DomainError, MasterId, MoneyKopeks, Slug, UserId};
use sqlx::{PgPool, Row};
use uuid::Uuid;

#[derive(Clone)]
pub struct PgShowcaseRepo {
    pool: PgPool,
}

impl PgShowcaseRepo {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }

    fn map_master(row: &sqlx::postgres::PgRow) -> Result<MasterProfile, DomainError> {
        let slug_raw: String = row.try_get("slug").map_err(map_sqlx_err)?;
        Ok(MasterProfile {
            id: MasterId(row.try_get("id").map_err(map_sqlx_err)?),
            user_id: UserId(row.try_get("user_id").map_err(map_sqlx_err)?),
            slug: Slug::parse(&slug_raw)?,
            display_name: row.try_get("display_name").map_err(map_sqlx_err)?,
            specialty: row.try_get("specialty").map_err(map_sqlx_err)?,
            bio: row.try_get("bio").map_err(map_sqlx_err)?,
            city: row.try_get("city").map_err(map_sqlx_err)?,
            avatar_url: row.try_get("avatar_url").map_err(map_sqlx_err)?,
            is_indexed: row.try_get("is_indexed").map_err(map_sqlx_err)?,
            is_published: row.try_get("is_published").map_err(map_sqlx_err)?,
            is_blocked: row.try_get("is_blocked").map_err(map_sqlx_err)?,
            payment_sbp_phone: row.try_get("payment_sbp_phone").map_err(map_sqlx_err)?,
            payment_card_hint: row.try_get("payment_card_hint").map_err(map_sqlx_err)?,
            payment_qr_url: row.try_get("payment_qr_url").map_err(map_sqlx_err)?,
            payment_link: row.try_get("payment_link").map_err(map_sqlx_err)?,
            payment_note: row.try_get("payment_note").map_err(map_sqlx_err)?,
            kopek_hint_enabled: row.try_get("kopek_hint_enabled").map_err(map_sqlx_err)?,
            pickup_enabled: row.try_get("pickup_enabled").map_err(map_sqlx_err)?,
            pickup_address: row.try_get("pickup_address").map_err(map_sqlx_err)?,
            pickup_schedule: row.try_get("pickup_schedule").map_err(map_sqlx_err)?,
            pickup_contact: row.try_get("pickup_contact").map_err(map_sqlx_err)?,
            delivery_cdek_enabled: row.try_get("delivery_cdek_enabled").map_err(map_sqlx_err)?,
            delivery_post_enabled: row.try_get("delivery_post_enabled").map_err(map_sqlx_err)?,
            bonus_enabled: row.try_get("bonus_enabled").map_err(map_sqlx_err)?,
            bonus_welcome_points: row.try_get("bonus_welcome_points").map_err(map_sqlx_err)?,
            bonus_percent: row.try_get("bonus_percent").map_err(map_sqlx_err)?,
            bonus_max_redeem_percent: row
                .try_get("bonus_max_redeem_percent")
                .map_err(map_sqlx_err)?,
            require_client_email: row.try_get("require_client_email").map_err(map_sqlx_err)?,
            created_at: row.try_get("created_at").map_err(map_sqlx_err)?,
            updated_at: row.try_get("updated_at").map_err(map_sqlx_err)?,
        })
    }

    fn map_item(row: &sqlx::postgres::PgRow) -> Result<CatalogItem, DomainError> {
        let cat_raw: String = row.try_get("category").map_err(map_sqlx_err)?;
        let prepay_raw: String = row.try_get("prepay_mode").map_err(map_sqlx_err)?;
        let price_raw: i64 = row.try_get("price_kopeks").map_err(map_sqlx_err)?;
        let photos_json: serde_json::Value = row.try_get("photos").map_err(map_sqlx_err)?;
        let photos: Vec<String> = serde_json::from_value(photos_json).unwrap_or_default();

        Ok(CatalogItem {
            id: row.try_get("id").map_err(map_sqlx_err)?,
            master_id: MasterId(row.try_get("master_id").map_err(map_sqlx_err)?),
            category: ItemCategory::parse(&cat_raw)?,
            title: row.try_get("title").map_err(map_sqlx_err)?,
            description: row.try_get("description").map_err(map_sqlx_err)?,
            price_kopeks: MoneyKopeks::new(price_raw)?,
            prepay_mode: PrepayMode::parse(&prepay_raw)?,
            prepay_value: row.try_get("prepay_value").map_err(map_sqlx_err)?,
            duration_label: row.try_get("duration_label").map_err(map_sqlx_err)?,
            photos,
            is_active: row.try_get("is_active").map_err(map_sqlx_err)?,
            sort_order: row.try_get("sort_order").map_err(map_sqlx_err)?,
            created_at: row.try_get("created_at").map_err(map_sqlx_err)?,
            updated_at: row.try_get("updated_at").map_err(map_sqlx_err)?,
        })
    }
}

fn map_sqlx_err(err: sqlx::Error) -> DomainError {
    match &err {
        sqlx::Error::Database(db_err) => {
            let sql_state = db_err.code().map(|c| c.into_owned()).unwrap_or_default();
            tracing::error!(error_kind = "database", sql_state = %sql_state, "postgres showcase repository error");
            if sql_state == "23505" {
                return DomainError::Conflict("Этот адрес витрины уже занят другим мастером".into());
            }
        }
        sqlx::Error::RowNotFound => {
            tracing::warn!(error_kind = "row_not_found", "postgres showcase row not found");
            return DomainError::NotFound("Запись витрины не найдена".into());
        }
        _ => {
            tracing::error!(error_kind = "other", "postgres showcase repository error");
        }
    }
    DomainError::Internal("Ошибка хранилища данных".into())
}

const MASTER_COLUMNS: &str = "id, user_id, slug, display_name, specialty, bio, city, avatar_url, \
    is_indexed, is_published, is_blocked, payment_sbp_phone, payment_card_hint, payment_qr_url, \
    payment_link, payment_note, kopek_hint_enabled, pickup_enabled, pickup_address, \
    pickup_schedule, pickup_contact, delivery_cdek_enabled, delivery_post_enabled, bonus_enabled, \
    bonus_welcome_points, bonus_percent, bonus_max_redeem_percent, require_client_email, \
    created_at, updated_at";

const ITEM_COLUMNS: &str = "id, master_id, category, title, description, price_kopeks, \
    prepay_mode, prepay_value, duration_label, photos, is_active, sort_order, created_at, updated_at";

#[async_trait]
impl MasterLookupPort for PgShowcaseRepo {
    async fn find_master_id_by_user(&self, user_id: UserId) -> Result<Option<MasterId>, DomainError> {
        let id: Option<Uuid> =
            sqlx::query_scalar("SELECT id FROM masters WHERE user_id = $1")
                .bind(user_id.0)
                .fetch_optional(&self.pool)
                .await
                .map_err(map_sqlx_err)?;
        Ok(id.map(MasterId))
    }
}

#[async_trait]
impl ShowcaseRepo for PgShowcaseRepo {
    async fn find_master_by_user(&self, user_id: UserId) -> Result<Option<MasterProfile>, DomainError> {
        let sql = format!("SELECT {MASTER_COLUMNS} FROM masters WHERE user_id = $1");
        let row = sqlx::query(&sql)
            .bind(user_id.0)
            .fetch_optional(&self.pool)
            .await
            .map_err(map_sqlx_err)?;
        row.as_ref().map(Self::map_master).transpose()
    }

    async fn find_master_by_slug(&self, slug: &Slug) -> Result<Option<MasterProfile>, DomainError> {
        let sql = format!("SELECT {MASTER_COLUMNS} FROM masters WHERE slug = $1");
        let row = sqlx::query(&sql)
            .bind(slug.as_str())
            .fetch_optional(&self.pool)
            .await
            .map_err(map_sqlx_err)?;
        row.as_ref().map(Self::map_master).transpose()
    }

    async fn upsert_master(
        &self,
        user_id: UserId,
        input: &UpsertMasterProfileInput,
    ) -> Result<MasterProfile, DomainError> {
        let new_id = Uuid::now_v7();
        let sql = format!(
            "INSERT INTO masters (
                id, user_id, slug, display_name, specialty, bio, city, avatar_url,
                is_indexed, is_published, payment_sbp_phone, payment_card_hint, payment_qr_url,
                payment_link, payment_note, kopek_hint_enabled, pickup_enabled, pickup_address,
                pickup_schedule, pickup_contact, delivery_cdek_enabled, delivery_post_enabled,
                bonus_enabled, bonus_welcome_points, bonus_percent, bonus_max_redeem_percent,
                require_client_email
            ) VALUES (
                $1, $2, $3, $4, $5, $6, $7, $8,
                $9, $10, $11, $12, $13,
                $14, $15, $16, $17, $18,
                $19, $20, $21, $22,
                $23, $24, $25, $26,
                $27
            )
            ON CONFLICT (user_id) DO UPDATE SET
                slug = EXCLUDED.slug,
                display_name = EXCLUDED.display_name,
                specialty = EXCLUDED.specialty,
                bio = EXCLUDED.bio,
                city = EXCLUDED.city,
                avatar_url = EXCLUDED.avatar_url,
                is_indexed = EXCLUDED.is_indexed,
                is_published = EXCLUDED.is_published,
                payment_sbp_phone = EXCLUDED.payment_sbp_phone,
                payment_card_hint = EXCLUDED.payment_card_hint,
                payment_qr_url = EXCLUDED.payment_qr_url,
                payment_link = EXCLUDED.payment_link,
                payment_note = EXCLUDED.payment_note,
                kopek_hint_enabled = EXCLUDED.kopek_hint_enabled,
                pickup_enabled = EXCLUDED.pickup_enabled,
                pickup_address = EXCLUDED.pickup_address,
                pickup_schedule = EXCLUDED.pickup_schedule,
                pickup_contact = EXCLUDED.pickup_contact,
                delivery_cdek_enabled = EXCLUDED.delivery_cdek_enabled,
                delivery_post_enabled = EXCLUDED.delivery_post_enabled,
                bonus_enabled = EXCLUDED.bonus_enabled,
                bonus_welcome_points = EXCLUDED.bonus_welcome_points,
                bonus_percent = EXCLUDED.bonus_percent,
                bonus_max_redeem_percent = EXCLUDED.bonus_max_redeem_percent,
                require_client_email = EXCLUDED.require_client_email,
                updated_at = now()
            RETURNING {MASTER_COLUMNS}"
        );

        let row = sqlx::query(&sql)
            .bind(new_id)
            .bind(user_id.0)
            .bind(input.slug.as_str())
            .bind(&input.display_name)
            .bind(&input.specialty)
            .bind(&input.bio)
            .bind(&input.city)
            .bind(&input.avatar_url)
            .bind(input.is_indexed)
            .bind(input.is_published)
            .bind(&input.payment_sbp_phone)
            .bind(&input.payment_card_hint)
            .bind(&input.payment_qr_url)
            .bind(&input.payment_link)
            .bind(&input.payment_note)
            .bind(input.kopek_hint_enabled)
            .bind(input.pickup_enabled)
            .bind(&input.pickup_address)
            .bind(&input.pickup_schedule)
            .bind(&input.pickup_contact)
            .bind(input.delivery_cdek_enabled)
            .bind(input.delivery_post_enabled)
            .bind(input.bonus_enabled)
            .bind(input.bonus_welcome_points)
            .bind(input.bonus_percent)
            .bind(input.bonus_max_redeem_percent)
            .bind(input.require_client_email)
            .fetch_one(&self.pool)
            .await
            .map_err(map_sqlx_err)?;

        Self::map_master(&row)
    }

    async fn list_items_by_master(
        &self,
        master_id: MasterId,
        only_active: bool,
    ) -> Result<Vec<CatalogItem>, DomainError> {
        let sql = if only_active {
            format!(
                "SELECT {ITEM_COLUMNS} FROM catalog_items
                 WHERE master_id = $1 AND is_active = TRUE
                 ORDER BY sort_order ASC, created_at DESC
                 LIMIT 200"
            )
        } else {
            format!(
                "SELECT {ITEM_COLUMNS} FROM catalog_items
                 WHERE master_id = $1
                 ORDER BY sort_order ASC, created_at DESC
                 LIMIT 200"
            )
        };
        let rows = sqlx::query(&sql)
            .bind(master_id.0)
            .fetch_all(&self.pool)
            .await
            .map_err(map_sqlx_err)?;
        rows.iter().map(Self::map_item).collect()
    }

    async fn find_item_owner(&self, item_id: Uuid) -> Result<Option<MasterId>, DomainError> {
        let owner: Option<Uuid> =
            sqlx::query_scalar("SELECT master_id FROM catalog_items WHERE id = $1")
                .bind(item_id)
                .fetch_optional(&self.pool)
                .await
                .map_err(map_sqlx_err)?;
        Ok(owner.map(MasterId))
    }

    async fn create_item(
        &self,
        master_id: MasterId,
        input: &UpsertCatalogItemInput,
    ) -> Result<CatalogItem, DomainError> {
        let id = Uuid::now_v7();
        let photos_json = serde_json::to_value(&input.photos)
            .map_err(|_| DomainError::Internal("failed to serialize photos".into()))?;
        let sql = format!(
            "INSERT INTO catalog_items (
                id, master_id, category, title, description, price_kopeks,
                prepay_mode, prepay_value, duration_label, photos, is_active, sort_order
            ) VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12)
            RETURNING {ITEM_COLUMNS}"
        );
        let row = sqlx::query(&sql)
            .bind(id)
            .bind(master_id.0)
            .bind(input.category.as_str())
            .bind(&input.title)
            .bind(&input.description)
            .bind(input.price_kopeks.as_i64())
            .bind(input.prepay_mode.as_str())
            .bind(input.prepay_value)
            .bind(&input.duration_label)
            .bind(photos_json)
            .bind(input.is_active)
            .bind(input.sort_order)
            .fetch_one(&self.pool)
            .await
            .map_err(map_sqlx_err)?;
        Self::map_item(&row)
    }

    async fn update_item(
        &self,
        master_id: MasterId,
        item_id: Uuid,
        input: &UpsertCatalogItemInput,
    ) -> Result<CatalogItem, DomainError> {
        let photos_json = serde_json::to_value(&input.photos)
            .map_err(|_| DomainError::Internal("failed to serialize photos".into()))?;
        let sql = format!(
            "UPDATE catalog_items
             SET category = $3, title = $4, description = $5, price_kopeks = $6,
                 prepay_mode = $7, prepay_value = $8, duration_label = $9,
                 photos = $10, is_active = $11, sort_order = $12, updated_at = now()
             WHERE id = $1 AND master_id = $2
             RETURNING {ITEM_COLUMNS}"
        );
        let row = sqlx::query(&sql)
            .bind(item_id)
            .bind(master_id.0)
            .bind(input.category.as_str())
            .bind(&input.title)
            .bind(&input.description)
            .bind(input.price_kopeks.as_i64())
            .bind(input.prepay_mode.as_str())
            .bind(input.prepay_value)
            .bind(&input.duration_label)
            .bind(photos_json)
            .bind(input.is_active)
            .bind(input.sort_order)
            .fetch_one(&self.pool)
            .await
            .map_err(map_sqlx_err)?;
        Self::map_item(&row)
    }

    async fn delete_item(&self, master_id: MasterId, item_id: Uuid) -> Result<(), DomainError> {
        let res = sqlx::query("DELETE FROM catalog_items WHERE id = $1 AND master_id = $2")
            .bind(item_id)
            .bind(master_id.0)
            .execute(&self.pool)
            .await
            .map_err(map_sqlx_err)?;
        if res.rows_affected() == 0 {
            return Err(DomainError::NotFound("Позиция витрины не найдена".into()));
        }
        Ok(())
    }
}
