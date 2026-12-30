use crate::{DomainError, MasterId, MoneyKopeks, Slug, UserId};
use async_trait::async_trait;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

pub const RESERVED_SLUGS: &[&str] = &[
    "api", "app", "admin", "login", "logout", "healthz", "metrics", "assets", "fonts", "media",
    "static", "public", "master", "client", "support", "help", "about", "privacy", "terms",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ItemCategory {
    Ready,
    Custom,
    Service,
    Workshop,
}

impl ItemCategory {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Ready => "ready",
            Self::Custom => "custom",
            Self::Service => "service",
            Self::Workshop => "workshop",
        }
    }

    pub fn parse(raw: &str) -> Result<Self, DomainError> {
        match raw.trim() {
            "ready" => Ok(Self::Ready),
            "custom" => Ok(Self::Custom),
            "service" => Ok(Self::Service),
            "workshop" => Ok(Self::Workshop),
            _ => Err(DomainError::Validation(
                "Допустимые категории: ready, custom, service, workshop".into(),
            )),
        }
    }

    pub fn is_physical_item(self) -> bool {
        matches!(self, Self::Ready | Self::Custom)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PrepayMode {
    None,
    Percent,
    Fixed,
    Full,
}

impl PrepayMode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::None => "none",
            Self::Percent => "percent",
            Self::Fixed => "fixed",
            Self::Full => "full",
        }
    }

    pub fn parse(raw: &str) -> Result<Self, DomainError> {
        match raw.trim() {
            "none" => Ok(Self::None),
            "percent" => Ok(Self::Percent),
            "fixed" => Ok(Self::Fixed),
            "full" => Ok(Self::Full),
            _ => Err(DomainError::Validation(
                "Допустимые режимы предоплаты: none, percent, fixed, full".into(),
            )),
        }
    }

    /// Проверяет согласованность режима предоплаты и вычисляет сумму предоплаты в копейках.
    pub fn validate_and_compute(
        self,
        price: MoneyKopeks,
        raw_value: i64,
    ) -> Result<(i64, MoneyKopeks), DomainError> {
        match self {
            Self::None => Ok((0, MoneyKopeks::new(0)?)),
            Self::Full => Ok((0, price)),
            Self::Percent => {
                if !(1..=99).contains(&raw_value) {
                    return Err(DomainError::Validation(
                        "Процент предоплаты должен быть от 1 до 99".into(),
                    ));
                }
                let prepay = (i128::from(price.as_i64()) * i128::from(raw_value)) / 100;
                let prepay_i64 = i64::try_from(prepay).map_err(|_| {
                    DomainError::Validation("Сумма предоплаты превышает допустимый предел".into())
                })?;
                Ok((raw_value, MoneyKopeks::new(prepay_i64)?))
            }
            Self::Fixed => {
                if raw_value <= 0 || raw_value > price.as_i64() {
                    return Err(DomainError::Validation(
                        "Фиксированная предоплата должна быть больше 0 и не превышать цену позиции"
                            .into(),
                    ));
                }
                Ok((raw_value, MoneyKopeks::new(raw_value)?))
            }
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MasterProfile {
    pub id: MasterId,
    pub user_id: UserId,
    pub slug: Slug,
    pub display_name: String,
    pub specialty: String,
    pub bio: String,
    pub city: String,
    pub avatar_url: Option<String>,
    pub is_indexed: bool,
    pub is_published: bool,
    pub is_blocked: bool,
    pub payment_sbp_phone: Option<String>,
    pub payment_card_hint: Option<String>,
    pub payment_qr_url: Option<String>,
    pub payment_link: Option<String>,
    pub payment_note: String,
    pub kopek_hint_enabled: bool,
    pub pickup_enabled: bool,
    pub pickup_address: String,
    pub pickup_schedule: String,
    pub pickup_contact: String,
    pub delivery_cdek_enabled: bool,
    pub delivery_post_enabled: bool,
    pub bonus_enabled: bool,
    pub bonus_welcome_points: i32,
    pub bonus_percent: i32,
    pub bonus_max_redeem_percent: i32,
    pub require_client_email: bool,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone)]
pub struct UpsertMasterProfileInput {
    pub slug: Slug,
    pub display_name: String,
    pub specialty: String,
    pub bio: String,
    pub city: String,
    pub avatar_url: Option<String>,
    pub is_indexed: bool,
    pub is_published: bool,
    pub payment_sbp_phone: Option<String>,
    pub payment_card_hint: Option<String>,
    pub payment_qr_url: Option<String>,
    pub payment_link: Option<String>,
    pub payment_note: String,
    pub kopek_hint_enabled: bool,
    pub pickup_enabled: bool,
    pub pickup_address: String,
    pub pickup_schedule: String,
    pub pickup_contact: String,
    pub delivery_cdek_enabled: bool,
    pub delivery_post_enabled: bool,
    pub bonus_enabled: bool,
    pub bonus_welcome_points: i32,
    pub bonus_percent: i32,
    pub bonus_max_redeem_percent: i32,
    pub require_client_email: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CatalogItem {
    pub id: Uuid,
    pub master_id: MasterId,
    pub category: ItemCategory,
    pub title: String,
    pub description: String,
    pub price_kopeks: MoneyKopeks,
    pub prepay_mode: PrepayMode,
    pub prepay_value: i64,
    pub duration_label: String,
    pub photos: Vec<String>,
    pub is_active: bool,
    pub sort_order: i32,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone)]
pub struct UpsertCatalogItemInput {
    pub category: ItemCategory,
    pub title: String,
    pub description: String,
    pub price_kopeks: MoneyKopeks,
    pub prepay_mode: PrepayMode,
    pub prepay_value: i64,
    pub duration_label: String,
    pub photos: Vec<String>,
    pub is_active: bool,
    pub sort_order: i32,
}

#[derive(Debug, Clone)]
pub struct ProcessedImage {
    pub bytes: Vec<u8>,
    pub content_type: String,
}

#[derive(Debug, Clone)]
pub struct StoredMedia {
    pub id: Uuid,
    pub url: String,
    pub content_type: String,
    pub size_bytes: i32,
}

#[derive(Debug, Clone)]
pub struct MediaBlob {
    pub content_type: String,
    pub bytes: Vec<u8>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PublicStorefront {
    pub master: MasterProfile,
    pub items: Vec<CatalogItem>,
}

#[async_trait]
pub trait ShowcaseRepo: Send + Sync {
    async fn find_master_by_user(&self, user_id: UserId) -> Result<Option<MasterProfile>, DomainError>;
    async fn find_master_by_slug(&self, slug: &Slug) -> Result<Option<MasterProfile>, DomainError>;
    async fn upsert_master(
        &self,
        user_id: UserId,
        input: &UpsertMasterProfileInput,
    ) -> Result<MasterProfile, DomainError>;

    async fn list_items_by_master(
        &self,
        master_id: MasterId,
        only_active: bool,
    ) -> Result<Vec<CatalogItem>, DomainError>;

    async fn find_item_owner(&self, item_id: Uuid) -> Result<Option<MasterId>, DomainError>;

    async fn create_item(
        &self,
        master_id: MasterId,
        input: &UpsertCatalogItemInput,
    ) -> Result<CatalogItem, DomainError>;

    async fn update_item(
        &self,
        master_id: MasterId,
        item_id: Uuid,
        input: &UpsertCatalogItemInput,
    ) -> Result<CatalogItem, DomainError>;

    async fn delete_item(&self, master_id: MasterId, item_id: Uuid) -> Result<(), DomainError>;
}

#[async_trait]
pub trait ImageProcessorPort: Send + Sync {
    async fn encode_webp_preview(&self, raw_bytes: Vec<u8>) -> Result<ProcessedImage, DomainError>;
}

#[async_trait]
pub trait MediaStoragePort: Send + Sync {
    async fn store_media(
        &self,
        master_id: MasterId,
        image: ProcessedImage,
    ) -> Result<StoredMedia, DomainError>;

    async fn load_media(&self, media_id: Uuid) -> Result<Option<MediaBlob>, DomainError>;

    /// Удаляет медиафайлы по списку URL (из S3 РФ и/или локальной таблицы `media_assets`) при 152-ФЗ удалении ПДн.
    async fn delete_media_urls(&self, urls: &[String]) -> Result<usize, DomainError>;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prepay_mode_validation_and_math() {
        let price = MoneyKopeks::new(450_000).unwrap();
        assert_eq!(
            PrepayMode::None.validate_and_compute(price, 0).unwrap().1.as_i64(),
            0
        );
        assert_eq!(
            PrepayMode::Full.validate_and_compute(price, 0).unwrap().1.as_i64(),
            450_000
        );
        assert_eq!(
            PrepayMode::Percent.validate_and_compute(price, 30).unwrap().1.as_i64(),
            135_000
        );
        assert!(PrepayMode::Percent.validate_and_compute(price, 100).is_err());
        assert_eq!(
            PrepayMode::Fixed.validate_and_compute(price, 100_000).unwrap().1.as_i64(),
            100_000
        );
        assert!(PrepayMode::Fixed.validate_and_compute(price, 500_000).is_err());
    }
}
