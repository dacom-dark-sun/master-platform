use crate::{DomainError, MasterId, UserId};
use async_trait::async_trait;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use uuid::Uuid;

/// Разрешённые области доступа внешних Bearer API-токенов (ИИ-агент).
/// Массовые рассылки (`announcements:send`) и действия оператора строго запрещены для API-токенов.
pub const ALLOWED_AGENT_SCOPES: &[&str] = &[
    "account:read",
    "showcase:read",
    "showcase:write",
    "qr:read",
    "qr:write",
    "orders:read",
    "orders:write",
    "crm:read",
    "crm:write",
    "announcements:read",
    "social:read",
    "social:draft",
    "social:write",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AbuseReason {
    Spam,
    Fraud,
    Inappropriate,
    PdnViolation,
    Other,
}

impl AbuseReason {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Spam => "spam",
            Self::Fraud => "fraud",
            Self::Inappropriate => "inappropriate",
            Self::PdnViolation => "pdn_violation",
            Self::Other => "other",
        }
    }

    pub fn parse(raw: &str) -> Result<Self, DomainError> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "spam" => Ok(Self::Spam),
            "fraud" => Ok(Self::Fraud),
            "inappropriate" => Ok(Self::Inappropriate),
            "pdn_violation" => Ok(Self::PdnViolation),
            "other" => Ok(Self::Other),
            _ => Err(DomainError::Validation("Неизвестная причина жалобы".into())),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AbuseReportStatus {
    Open,
    Resolved,
    Dismissed,
}

impl AbuseReportStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Open => "open",
            Self::Resolved => "resolved",
            Self::Dismissed => "dismissed",
        }
    }

    pub fn parse(raw: &str) -> Result<Self, DomainError> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "open" => Ok(Self::Open),
            "resolved" => Ok(Self::Resolved),
            "dismissed" => Ok(Self::Dismissed),
            _ => Err(DomainError::Validation("Неизвестный статус жалобы".into())),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AbuseReport {
    pub id: Uuid,
    pub reporter_user_id: UserId,
    pub target_master_id: MasterId,
    pub target_master_slug: String,
    pub target_master_name: String,
    pub target_master_blocked: bool,
    pub target_master_broadcasts_blocked: bool,
    pub announcement_id: Option<Uuid>,
    pub reason: AbuseReason,
    pub details: String,
    pub status: AbuseReportStatus,
    pub resolution_note: String,
    pub resolved_by_user_id: Option<UserId>,
    pub created_at: DateTime<Utc>,
    pub resolved_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone)]
pub struct CreateAbuseReportInput {
    pub target_master_id: MasterId,
    pub announcement_id: Option<Uuid>,
    pub reason: AbuseReason,
    pub details: String,
}

impl CreateAbuseReportInput {
    pub fn validate(&self) -> Result<String, DomainError> {
        let details = self.details.trim();
        if details.chars().count() < 5 || details.chars().count() > 1000 {
            return Err(DomainError::Validation(
                "Описание жалобы должно содержать от 5 до 1000 символов".into(),
            ));
        }
        Ok(details.to_string())
    }
}

#[derive(Debug, Clone)]
pub struct ResolveAbuseReportInput {
    pub status: AbuseReportStatus,
    pub resolution_note: String,
    pub block_storefront: bool,
    pub block_broadcasts: bool,
}

impl ResolveAbuseReportInput {
    pub fn validate(&self) -> Result<String, DomainError> {
        if self.status == AbuseReportStatus::Open {
            return Err(DomainError::Validation(
                "Укажите итоговый статус жалобы: resolved или dismissed".into(),
            ));
        }
        if self.status == AbuseReportStatus::Dismissed
            && (self.block_storefront || self.block_broadcasts)
        {
            return Err(DomainError::Validation(
                "При отклонении жалобы нельзя применять блокировки витрины или рассылок".into(),
            ));
        }
        let note = self.resolution_note.trim();
        if note.chars().count() > 500 {
            return Err(DomainError::Validation(
                "Комментарий решения не должен превышать 500 символов".into(),
            ));
        }
        Ok(note.to_string())
    }
}

#[derive(Debug, Clone)]
pub struct ModerateMasterInput {
    pub is_blocked: Option<bool>,
    pub is_broadcasts_blocked: Option<bool>,
    pub note: String,
}

impl ModerateMasterInput {
    pub fn validate(&self) -> Result<String, DomainError> {
        if self.is_blocked.is_none() && self.is_broadcasts_blocked.is_none() {
            return Err(DomainError::Validation(
                "Укажите хотя бы одно ограничение для витрины или анонсов".into(),
            ));
        }
        let note = self.note.trim();
        if note.chars().count() > 500 {
            return Err(DomainError::Validation(
                "Комментарий модерации не должен превышать 500 символов".into(),
            ));
        }
        Ok(note.to_string())
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModeratedMasterSummary {
    pub master_id: MasterId,
    pub slug: String,
    pub display_name: String,
    pub is_blocked: bool,
    pub is_broadcasts_blocked: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AnonymizeUserResult {
    pub user_id: UserId,
    pub anonymized_clients_count: i64,
    pub anonymized_orders_count: i64,
    pub revoked_sessions_count: i64,
    pub revoked_tokens_count: i64,
    pub completed_at: DateTime<Utc>,
    #[serde(skip)]
    pub media_urls_to_purge: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ApiTokenMeta {
    pub id: Uuid,
    pub name: String,
    pub prefix: String,
    pub scopes: Vec<String>,
    pub last_used_at: Option<DateTime<Utc>>,
    pub revoked_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone)]
pub struct CreatedApiToken {
    pub meta: ApiTokenMeta,
    pub raw_token: String,
}

#[derive(Debug, Clone)]
pub struct CreateApiTokenInput {
    pub name: String,
    pub scopes: Vec<String>,
}

impl CreateApiTokenInput {
    pub fn validate(&self) -> Result<(String, Vec<String>), DomainError> {
        let name = self.name.trim();
        if name.chars().count() < 2 || name.chars().count() > 80 {
            return Err(DomainError::Validation(
                "Название API-токена должно содержать от 2 до 80 символов".into(),
            ));
        }
        if self.scopes.is_empty() || self.scopes.len() > ALLOWED_AGENT_SCOPES.len() {
            return Err(DomainError::Validation(
                "Выберите от 1 до 10 разрешений для API-токена".into(),
            ));
        }
        let mut unique = BTreeSet::new();
        for raw_scope in &self.scopes {
            let s = raw_scope.trim().to_ascii_lowercase();
            if s.starts_with("admin")
                || s.starts_with("operator")
                || s == "*"
                || s == "announcements:send"
                || s == "announcements:write"
            {
                return Err(DomainError::Forbidden(format!(
                    "Разрешение {s} недоступно для внешних API-токенов"
                )));
            }
            if !ALLOWED_AGENT_SCOPES.contains(&s.as_str()) {
                return Err(DomainError::Validation(format!(
                    "Неизвестное разрешение API-токена: {s}"
                )));
            }
            unique.insert(s);
        }
        Ok((name.to_string(), unique.into_iter().collect()))
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FailedJobSummary {
    pub id: Uuid,
    pub job_type: String,
    pub attempts: i32,
    pub max_attempts: i32,
    pub last_error_code: Option<String>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct JobsHealthSummary {
    pub pending: i64,
    pub processing: i64,
    pub done: i64,
    pub failed: i64,
    pub recent_failed: Vec<FailedJobSummary>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AuditLogEntry {
    pub id: Uuid,
    pub actor_user_id: Option<UserId>,
    pub api_token_id: Option<Uuid>,
    pub action: String,
    pub target_type: String,
    pub target_id: Option<Uuid>,
    pub outcome: String,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Copy)]
pub struct OperatorCursor {
    pub created_at: DateTime<Utc>,
    pub id: Uuid,
}

#[derive(Debug, Clone)]
pub struct AbuseReportPage {
    pub items: Vec<AbuseReport>,
    pub next_cursor: Option<OperatorCursor>,
}

#[derive(Debug, Clone)]
pub struct AuditLogPage {
    pub items: Vec<AuditLogEntry>,
    pub next_cursor: Option<OperatorCursor>,
}

#[derive(Debug, Clone)]
pub struct ClaimedPurgeMediaJob {
    pub job_id: Uuid,
    pub attempts: i32,
    pub max_attempts: i32,
    pub url: String,
}

#[async_trait]
pub trait OperatorRepoPort: Send + Sync {
    async fn create_abuse_report(
        &self,
        reporter_user_id: UserId,
        target_master_id: MasterId,
        announcement_id: Option<Uuid>,
        reason: AbuseReason,
        details: &str,
    ) -> Result<AbuseReport, DomainError>;

    async fn list_abuse_reports(
        &self,
        status: Option<AbuseReportStatus>,
        cursor: Option<OperatorCursor>,
        limit: i64,
    ) -> Result<AbuseReportPage, DomainError>;

    async fn resolve_abuse_report(
        &self,
        report_id: Uuid,
        operator_user_id: UserId,
        status: AbuseReportStatus,
        resolution_note: &str,
        block_storefront: bool,
        block_broadcasts: bool,
    ) -> Result<AbuseReport, DomainError>;

    async fn moderate_master(
        &self,
        master_id: MasterId,
        operator_user_id: UserId,
        is_blocked: Option<bool>,
        is_broadcasts_blocked: Option<bool>,
        note: &str,
    ) -> Result<ModeratedMasterSummary, DomainError>;

    async fn anonymize_user_pdn_152fz(
        &self,
        target_user_id: UserId,
        actor_user_id: UserId,
        is_self_deletion: bool,
    ) -> Result<AnonymizeUserResult, DomainError>;

    async fn get_jobs_health(&self) -> Result<JobsHealthSummary, DomainError>;

    async fn list_audit_log(
        &self,
        cursor: Option<OperatorCursor>,
        limit: i64,
    ) -> Result<AuditLogPage, DomainError>;

    async fn append_audit_log(
        &self,
        actor_user_id: Option<UserId>,
        api_token_id: Option<Uuid>,
        action: &str,
        target_type: &str,
        target_id: Option<Uuid>,
        outcome: &str,
    ) -> Result<(), DomainError>;

    async fn list_user_api_tokens(&self, user_id: UserId) -> Result<Vec<ApiTokenMeta>, DomainError>;

    async fn create_user_api_token(
        &self,
        user_id: UserId,
        name: &str,
        prefix: &str,
        token_hash: &str,
        scopes: &[String],
    ) -> Result<ApiTokenMeta, DomainError>;

    async fn revoke_user_api_token(
        &self,
        user_id: UserId,
        token_id: Uuid,
    ) -> Result<bool, DomainError>;

    async fn claim_purge_media_jobs(
        &self,
        limit: i64,
    ) -> Result<Vec<ClaimedPurgeMediaJob>, DomainError>;

    async fn mark_purge_media_job_succeeded(&self, job_id: Uuid) -> Result<(), DomainError>;

    async fn mark_purge_media_job_failed(
        &self,
        job_id: Uuid,
        attempts: i32,
        max_attempts: i32,
        error_code: &str,
    ) -> Result<bool, DomainError>;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn api_token_scopes_reject_bulk_broadcasts_and_operator_wildcards() {
        let ok = CreateApiTokenInput {
            name: "ИИ-помощник".into(),
            scopes: vec!["orders:read".into(), "showcase:write".into(), "orders:read".into()],
        };
        let (name, scopes) = ok.validate().unwrap();
        assert_eq!(name, "ИИ-помощник");
        assert_eq!(scopes, vec!["orders:read", "showcase:write"]);

        for forbidden in ["announcements:send", "announcements:write", "admin:all", "operator:delete", "*"] {
            let bad = CreateApiTokenInput {
                name: "Опасный токен".into(),
                scopes: vec![forbidden.into()],
            };
            assert!(matches!(bad.validate(), Err(DomainError::Forbidden(_))));
        }
    }
}
