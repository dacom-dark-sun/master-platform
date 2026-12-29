use crate::{DomainError, MasterId, MoneyKopeks, OrderId, UserId};
use async_trait::async_trait;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MasterClient {
    pub id: Uuid,
    pub master_id: MasterId,
    pub user_id: Option<UserId>,
    pub display_name: String,
    pub email: Option<String>,
    pub phone: Option<String>,
    pub source_qr_id: Option<Uuid>,
    pub source_label: String,
    pub notes: String,
    pub bonus_balance: i32,
    pub orders_count: i32,
    pub total_spent_kopeks: MoneyKopeks,
    pub last_order_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BonusEntry {
    pub id: Uuid,
    pub master_id: MasterId,
    pub client_id: Uuid,
    pub order_id: Option<OrderId>,
    pub delta_points: i32,
    pub balance_after: i32,
    pub reason: String,
    pub idempotency_key: String,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ClientMasterSummary {
    pub client_id: Uuid,
    pub master_id: MasterId,
    pub master_slug: String,
    pub master_display_name: String,
    pub master_specialty: String,
    pub master_city: String,
    pub master_avatar_url: Option<String>,
    pub bonus_enabled: bool,
    pub bonus_max_redeem_percent: i32,
    pub bonus_balance: i32,
    pub orders_count: i32,
    pub total_spent_kopeks: MoneyKopeks,
    pub source_label: String,
    pub last_order_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Copy)]
pub struct CrmCursor {
    pub created_at: DateTime<Utc>,
    pub id: Uuid,
}

#[derive(Debug, Clone)]
pub struct MasterClientPage {
    pub items: Vec<MasterClient>,
    pub next_cursor: Option<CrmCursor>,
}

#[derive(Debug, Clone)]
pub struct BonusLedgerPage {
    pub items: Vec<BonusEntry>,
    pub next_cursor: Option<CrmCursor>,
}

#[derive(Debug, Clone)]
pub struct ClientMasterListPage {
    pub items: Vec<ClientMasterSummary>,
    pub next_cursor: Option<CrmCursor>,
}

#[derive(Debug, Clone)]
pub struct CreateManualClientInput {
    pub display_name: String,
    pub email: Option<String>,
    pub phone: Option<String>,
    pub source_qr_id: Option<Uuid>,
    pub notes: String,
}

#[derive(Debug, Clone)]
pub struct UpdateClientInput {
    pub display_name: String,
    pub phone: Option<String>,
    pub notes: String,
}

#[derive(Debug, Clone)]
pub struct AdjustBonusInput {
    pub client_id: Uuid,
    pub order_id: Option<OrderId>,
    pub delta_points: i32,
    pub reason: String,
    pub idempotency_key: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExportFormat {
    Csv,
    Xlsx,
}

impl ExportFormat {
    pub fn parse(raw: &str) -> Result<Self, DomainError> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "csv" => Ok(Self::Csv),
            "xlsx" => Ok(Self::Xlsx),
            _ => Err(DomainError::Validation(
                "Допустимые форматы экспорта: csv, xlsx".into(),
            )),
        }
    }
}

pub fn validate_display_name(raw: &str) -> Result<String, DomainError> {
    let trimmed = raw.trim();
    if trimmed.chars().count() < 2 || trimmed.chars().count() > 80 {
        return Err(DomainError::Validation(
            "Имя клиента должно содержать от 2 до 80 символов".into(),
        ));
    }
    Ok(trimmed.to_string())
}

pub fn validate_optional_email(raw: Option<&str>) -> Result<Option<String>, DomainError> {
    let Some(val) = raw.map(str::trim).filter(|s| !s.is_empty()) else {
        return Ok(None);
    };
    let lower = val.to_ascii_lowercase();
    if lower.len() > 160 || !lower.contains('@') || !lower.contains('.') {
        return Err(DomainError::Validation(
            "Укажите корректный адрес электронной почты".into(),
        ));
    }
    Ok(Some(lower))
}

pub fn validate_optional_phone(raw: Option<&str>) -> Result<Option<String>, DomainError> {
    let Some(val) = raw.map(str::trim).filter(|s| !s.is_empty()) else {
        return Ok(None);
    };
    if val.chars().count() < 5 || val.chars().count() > 32 {
        return Err(DomainError::Validation(
            "Телефон должен содержать от 5 до 32 символов".into(),
        ));
    }
    Ok(Some(val.to_string()))
}

pub fn validate_notes(raw: &str) -> Result<String, DomainError> {
    let trimmed = raw.trim();
    if trimmed.chars().count() > 2000 {
        return Err(DomainError::Validation(
            "Заметки о клиенте не должны превышать 2000 символов".into(),
        ));
    }
    Ok(trimmed.to_string())
}

#[async_trait]
pub trait CrmRepo: Send + Sync {
    async fn list_clients(
        &self,
        master_id: MasterId,
        search_query: Option<&str>,
        source_qr_id: Option<Uuid>,
        cursor: Option<CrmCursor>,
        limit: i64,
    ) -> Result<MasterClientPage, DomainError>;

    async fn find_client_for_master(
        &self,
        master_id: MasterId,
        client_id: Uuid,
    ) -> Result<Option<MasterClient>, DomainError>;

    async fn create_manual_client(
        &self,
        master_id: MasterId,
        input: &CreateManualClientInput,
    ) -> Result<MasterClient, DomainError>;

    async fn update_client(
        &self,
        master_id: MasterId,
        client_id: Uuid,
        input: &UpdateClientInput,
    ) -> Result<MasterClient, DomainError>;

    async fn list_bonus_ledger(
        &self,
        master_id: MasterId,
        client_id: Uuid,
        cursor: Option<CrmCursor>,
        limit: i64,
    ) -> Result<BonusLedgerPage, DomainError>;

    /// Атомарно изменяет бонусный баланс клиента и записывает строку в `bonus_ledger` в одной транзакции.
    async fn adjust_bonus_atomic(
        &self,
        master_id: MasterId,
        input: &AdjustBonusInput,
    ) -> Result<(BonusEntry, Option<UserId>), DomainError>;

    /// Читает всех клиентов строго одного мастера батчами для потокового экспорта (без OFFSET).
    async fn list_clients_batch_for_export(
        &self,
        master_id: MasterId,
        cursor: Option<CrmCursor>,
        limit: i64,
    ) -> Result<MasterClientPage, DomainError>;

    /// Список «Мои мастера» для клиента с cursor-пагинацией (строго те мастера, с которыми у клиента есть карточка в CRM).
    async fn list_masters_for_client(
        &self,
        client_user_id: UserId,
        cursor: Option<CrmCursor>,
        limit: i64,
    ) -> Result<ClientMasterListPage, DomainError>;

    /// Привязывает существующие офлайн-карточки по подтверждённому email к user_id (склейка).
    async fn merge_offline_by_email(
        &self,
        user_id: UserId,
        email: &str,
    ) -> Result<u64, DomainError>;
}

pub trait ExportWriterPort: Send + Sync {
    fn encode_csv_header(&self) -> Result<Vec<u8>, DomainError>;
    fn encode_csv_batch(&self, rows: &[MasterClient]) -> Result<Vec<u8>, DomainError>;
    fn encode_csv(&self, rows: &[MasterClient]) -> Result<Vec<u8>, DomainError>;
    fn encode_xlsx(&self, rows: &[MasterClient]) -> Result<Vec<u8>, DomainError>;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_client_fields() {
        assert_eq!(validate_display_name("  Анна  ").unwrap(), "Анна");
        assert!(validate_display_name("А").is_err());
        assert_eq!(
            validate_optional_email(Some("Test@Example.RU")).unwrap(),
            Some("test@example.ru".to_string())
        );
        assert!(validate_optional_email(Some("bad-email")).is_err());
        assert_eq!(ExportFormat::parse("xlsx").unwrap(), ExportFormat::Xlsx);
        assert!(ExportFormat::parse("pdf").is_err());
    }
}
