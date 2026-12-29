use crate::{DomainError, MasterId, Slug};
use async_trait::async_trait;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QrDownloadFormat {
    Svg,
    Png,
    Pdf,
}

impl QrDownloadFormat {
    pub fn parse(raw: &str) -> Result<Self, DomainError> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "svg" => Ok(Self::Svg),
            "png" => Ok(Self::Png),
            "pdf" => Ok(Self::Pdf),
            _ => Err(DomainError::Validation(
                "Поддерживаются форматы скачивания: svg, png, pdf".into(),
            )),
        }
    }

    pub fn content_type(self) -> &'static str {
        match self {
            Self::Svg => "image/svg+xml; charset=utf-8",
            Self::Png => "image/png",
            Self::Pdf => "application/pdf",
        }
    }

    pub fn extension(self) -> &'static str {
        match self {
            Self::Svg => "svg",
            Self::Png => "png",
            Self::Pdf => "pdf",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct QrCodeRecord {
    pub id: Uuid,
    pub master_id: MasterId,
    pub code: String,
    pub label: String,
    pub welcome_bonus_points: i32,
    pub is_pinned: bool,
    pub scans_count: i64,
    pub clients_count: i64,
    pub orders_count: i64,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone)]
pub struct CreateQrInput {
    pub code: Option<String>,
    pub label: String,
    pub welcome_bonus_points: i32,
    pub is_pinned: bool,
}

#[derive(Debug, Clone)]
pub struct ResolvedQrTarget {
    pub qr_id: Uuid,
    pub master_id: MasterId,
    pub master_slug: Slug,
    pub code: String,
    pub label: String,
    pub welcome_bonus_points: i32,
}

#[derive(Debug, Clone)]
pub struct RenderedQrAsset {
    pub content_type: &'static str,
    pub extension: &'static str,
    pub bytes: Vec<u8>,
}

/// Нормализует и проверяет короткий код QR (ASCII латиница, цифры, дефис, подчёркивание, 3..48).
pub fn validate_qr_code(raw: &str) -> Result<String, DomainError> {
    let norm = raw.trim().to_ascii_lowercase();
    if norm.len() < 3 || norm.len() > 48 {
        return Err(DomainError::Validation(
            "Код QR должен содержать от 3 до 48 символов".into(),
        ));
    }
    let ok = norm
        .bytes()
        .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-' || b == b'_');
    if !ok || norm.starts_with('-') || norm.ends_with('-') {
        return Err(DomainError::Validation(
            "Код QR допускает только латиницу, цифры, дефис и подчёркивание".into(),
        ));
    }
    Ok(norm)
}

#[async_trait]
pub trait QrRepo: Send + Sync {
    async fn list_by_master(&self, master_id: MasterId) -> Result<Vec<QrCodeRecord>, DomainError>;
    /// Изолированная выборка строго с фильтром `WHERE id = $1 AND master_id = $2`.
    async fn find_by_id_for_master(
        &self,
        master_id: MasterId,
        qr_id: Uuid,
    ) -> Result<Option<QrCodeRecord>, DomainError>;
    /// Возвращает только факт существования записи (без чтения данных чужого тенанта) для различия 403 / 404.
    async fn exists_by_id(&self, qr_id: Uuid) -> Result<bool, DomainError>;
    async fn find_master_slug(&self, master_id: MasterId) -> Result<Option<Slug>, DomainError>;
    async fn create_qr(
        &self,
        master_id: MasterId,
        code: &str,
        label: &str,
        welcome_bonus_points: i32,
        is_pinned: bool,
    ) -> Result<QrCodeRecord, DomainError>;
    async fn pin_qr(&self, master_id: MasterId, qr_id: Uuid) -> Result<QrCodeRecord, DomainError>;
    async fn delete_qr(&self, master_id: MasterId, qr_id: Uuid) -> Result<(), DomainError>;
    async fn resolve_and_increment_scan(
        &self,
        code: &str,
    ) -> Result<Option<ResolvedQrTarget>, DomainError>;
}

pub trait QrRendererPort: Send + Sync {
    fn render_qr(
        &self,
        target_url: &str,
        slug_caption: &str,
        format: QrDownloadFormat,
    ) -> Result<RenderedQrAsset, DomainError>;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn qr_code_validation_normalizes_and_rejects_bad_chars() {
        assert_eq!(validate_qr_code("Fair-May_18").unwrap(), "fair-may_18");
        assert!(validate_qr_code("ab").is_err());
        assert!(validate_qr_code("ярмарка").is_err());
        assert!(validate_qr_code("-bad").is_err());
    }
}
