use crate::types::UserId;
use crate::DomainError;
use async_trait::async_trait;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// Валидированный email-адрес в нижнем регистре.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct Email(String);

impl Email {
    pub fn parse(raw: &str) -> Result<Self, DomainError> {
        let normalized = raw.trim().to_ascii_lowercase();
        if normalized.len() < 5 || normalized.len() > 254 {
            return Err(DomainError::Validation(
                "Введите корректный адрес электронной почты".into(),
            ));
        }
        let mut parts = normalized.split('@');
        let local = parts.next().unwrap_or("");
        let domain = parts.next().unwrap_or("");
        if local.is_empty()
            || domain.len() < 3
            || !domain.contains('.')
            || parts.next().is_some()
            || normalized.chars().any(char::is_whitespace)
        {
            return Err(DomainError::Validation(
                "Введите корректный адрес электронной почты".into(),
            ));
        }
        Ok(Self(normalized))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl TryFrom<String> for Email {
    type Error = DomainError;

    fn try_from(value: String) -> Result<Self, Self::Error> {
        Self::parse(&value)
    }
}

impl From<Email> for String {
    fn from(value: Email) -> Self {
        value.0
    }
}

/// Одноразовый 6-значный цифровой код подтверждения Email.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OtpCode(String);

impl OtpCode {
    pub fn parse(raw: &str) -> Result<Self, DomainError> {
        let cleaned = raw.trim();
        if cleaned.len() != 6 || !cleaned.bytes().all(|b| b.is_ascii_digit()) {
            return Err(DomainError::Validation(
                "Код подтверждения должен состоять из 6 цифр".into(),
            ));
        }
        Ok(Self(cleaned.to_string()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum UserRole {
    User,
    Operator,
}

impl UserRole {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::User => "user",
            Self::Operator => "operator",
        }
    }

    pub fn parse(raw: &str) -> Self {
        match raw {
            "operator" => Self::Operator,
            _ => Self::User,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AuthProvider {
    Vk,
    Yandex,
    Telegram,
    Email,
    Sandbox,
}

impl AuthProvider {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Vk => "vk",
            Self::Yandex => "yandex",
            Self::Telegram => "telegram",
            Self::Email => "email",
            Self::Sandbox => "sandbox",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OtpPurpose {
    Login,
    VerifyEmail,
}

impl OtpPurpose {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Login => "login",
            Self::VerifyEmail => "verify_email",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ConsentType {
    Pdn152Fz,
    MarketingAnnouncements,
}

impl ConsentType {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Pdn152Fz => "pdn_152fz",
            Self::MarketingAnnouncements => "marketing_announcements",
        }
    }

    pub fn parse(raw: &str) -> Result<Self, DomainError> {
        match raw {
            "pdn_152fz" => Ok(Self::Pdn152Fz),
            "marketing_announcements" => Ok(Self::MarketingAnnouncements),
            _ => Err(DomainError::Validation("Неизвестный тип согласия".into())),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct User {
    pub id: UserId,
    pub display_name: String,
    pub email: Option<Email>,
    pub email_verified_at: Option<DateTime<Utc>>,
    pub phone: Option<String>,
    pub role: UserRole,
    pub is_blocked: bool,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone)]
pub struct OtpChallenge {
    pub id: Uuid,
    pub email: Email,
    pub purpose: OtpPurpose,
    pub user_id: Option<UserId>,
    pub code_hash: String,
    pub attempts: i32,
    pub expires_at: DateTime<Utc>,
    pub consumed_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ConsentRecord {
    pub id: Uuid,
    pub user_id: UserId,
    pub consent_type: ConsentType,
    pub document_version: String,
    pub entry_point: String,
    pub granted: bool,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone)]
pub struct AtomicRegisterInput {
    pub display_name: String,
    pub email: Option<Email>,
    pub email_verified: bool,
    pub role: UserRole,
    pub provider: AuthProvider,
    pub provider_user_id: String,
    pub provider_username: Option<String>,
    pub document_version: String,
    pub entry_point: String,
    pub consent_marketing: bool,
    pub ip_hash: Option<String>,
    pub session_token_hash: String,
    pub user_agent_hash: Option<String>,
    pub session_expires_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OtpConsumeOutcome {
    Consumed,
    NotFoundOrExpired,
    WrongUser,
    MaxAttemptsExceeded,
    InvalidCode,
}

#[derive(Debug, Clone)]
pub struct AuthenticatedPrincipal {
    pub user: User,
    pub session_id: Option<Uuid>,
    pub api_token_id: Option<Uuid>,
    pub api_token_scopes: Option<Vec<String>>,
}

#[async_trait]
pub trait IdentityRepo: Send + Sync {
    async fn find_user_by_id(&self, user_id: UserId) -> Result<Option<User>, DomainError>;
    async fn find_user_by_email(&self, email: &Email) -> Result<Option<User>, DomainError>;
    async fn find_user_by_provider(
        &self,
        provider: AuthProvider,
        provider_user_id: &str,
    ) -> Result<Option<User>, DomainError>;

    async fn create_user(
        &self,
        display_name: &str,
        email: Option<&Email>,
        email_verified: bool,
        role: UserRole,
    ) -> Result<User, DomainError>;

    /// Атомарно в одной транзакции создаёт пользователя, связку провайдера, согласия 152-ФЗ и сессию.
    async fn register_user_atomic(
        &self,
        input: &AtomicRegisterInput,
    ) -> Result<(User, Uuid), DomainError>;

    async fn link_provider_identity(
        &self,
        user_id: UserId,
        provider: AuthProvider,
        provider_user_id: &str,
        provider_username: Option<&str>,
    ) -> Result<(), DomainError>;

    async fn update_user_verified_email(
        &self,
        user_id: UserId,
        email: &Email,
    ) -> Result<User, DomainError>;

    async fn create_session(
        &self,
        user_id: UserId,
        token_hash: &str,
        user_agent_hash: Option<&str>,
        expires_at: DateTime<Utc>,
    ) -> Result<Uuid, DomainError>;

    async fn find_session_user(
        &self,
        token_hash: &str,
    ) -> Result<Option<(Uuid, User)>, DomainError>;

    async fn revoke_session(&self, session_id: Uuid) -> Result<(), DomainError>;

    async fn find_api_token_user(
        &self,
        token_hash: &str,
    ) -> Result<Option<(Uuid, User, Vec<String>)>, DomainError>;

    async fn set_user_role(&self, user_id: UserId, role: UserRole) -> Result<User, DomainError>;

    /// Атомарно (под блокировкой email) проверяет лимит OTP за окно, инвалидирует прежние активные OTP и создаёт новый.
    #[allow(clippy::too_many_arguments)]
    async fn create_email_otp_rate_limited(
        &self,
        email: &Email,
        purpose: OtpPurpose,
        user_id: Option<UserId>,
        code_hash: &str,
        expires_at: DateTime<Utc>,
        rate_window_since: DateTime<Utc>,
        max_per_window: i64,
    ) -> Result<Uuid, DomainError>;

    /// Атомарно (под блокировкой строки FOR UPDATE) проверяет и потребляет OTP либо инкрементирует attempts.
    async fn verify_and_consume_otp_atomic(
        &self,
        email: &Email,
        purpose: OtpPurpose,
        expected_user_id: Option<UserId>,
        expected_code_hash: &str,
        max_attempts: i32,
    ) -> Result<OtpConsumeOutcome, DomainError>;

    async fn record_consent(
        &self,
        user_id: UserId,
        consent_type: ConsentType,
        document_version: &str,
        entry_point: &str,
        granted: bool,
        ip_hash: Option<&str>,
    ) -> Result<ConsentRecord, DomainError>;

    async fn list_consents(&self, user_id: UserId) -> Result<Vec<ConsentRecord>, DomainError>;
}

#[async_trait]
pub trait EmailSenderPort: Send + Sync {
    async fn send_otp(&self, to: &Email, code: &OtpCode, purpose: OtpPurpose)
        -> Result<(), DomainError>;
}

pub trait CryptoPort: Send + Sync {
    fn generate_session_token(&self) -> String;
    fn generate_otp_code(&self) -> OtpCode;
    fn hash_secret(&self, raw: &str) -> String;
    fn verify_secret_hash(&self, raw: &str, expected_hash: &str) -> bool;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn email_normalizes_and_rejects_invalid() {
        assert_eq!(
            Email::parse("  Master@Example.RU ").unwrap().as_str(),
            "master@example.ru"
        );
        assert!(Email::parse("invalid").is_err());
        assert!(Email::parse("a@b").is_err());
        assert!(Email::parse("a b@c.ru").is_err());
    }

    #[test]
    fn otp_code_requires_six_ascii_digits() {
        assert_eq!(OtpCode::parse(" 042199 ").unwrap().as_str(), "042199");
        assert!(OtpCode::parse("12345").is_err());
        assert!(OtpCode::parse("12345a").is_err());
    }
}
