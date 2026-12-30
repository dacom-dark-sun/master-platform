use chrono::{Duration, Utc};
use master_platform_domain::identity::{
    AtomicRegisterInput, AuthProvider, AuthenticatedPrincipal, ConsentRecord, ConsentType,
    CryptoPort, Email, EmailSenderPort, IdentityRepo, OtpCode, OtpConsumeOutcome, OtpPurpose, User,
    UserRole,
};
use master_platform_domain::{DomainError, UserId};
use std::sync::Arc;
use uuid::Uuid;

pub const DEFAULT_PDN_DOC_VERSION: &str = "152fz-2026-v1";
const OTP_TTL_MINUTES: i64 = 10;
const OTP_MAX_ATTEMPTS: i32 = 5;
const OTP_RATE_LIMIT_PER_EMAIL_10M: i64 = 5;
const SESSION_TTL_DAYS: i64 = 30;

#[derive(Debug, Clone)]
pub struct RequestOtpResult {
    pub expires_in_seconds: i64,
    /// Возвращается строго в режиме DEV_SANDBOX=1 для автоматических E2E-тестов.
    pub sandbox_code: Option<String>,
}

#[derive(Debug, Clone)]
pub struct LoginResult {
    pub user: User,
    pub session_token: String,
    pub is_new_user: bool,
}

#[derive(Clone)]
pub struct IdentityService {
    repo: Arc<dyn IdentityRepo>,
    email_sender: Arc<dyn EmailSenderPort>,
    crypto: Arc<dyn CryptoPort>,
    dev_sandbox: bool,
}

impl IdentityService {
    pub fn new(
        repo: Arc<dyn IdentityRepo>,
        email_sender: Arc<dyn EmailSenderPort>,
        crypto: Arc<dyn CryptoPort>,
        dev_sandbox: bool,
    ) -> Self {
        Self {
            repo,
            email_sender,
            crypto,
            dev_sandbox,
        }
    }

    pub async fn request_email_otp(
        &self,
        email: Email,
        purpose: OtpPurpose,
        current_user_id: Option<UserId>,
    ) -> Result<RequestOtpResult, DomainError> {
        if purpose == OtpPurpose::VerifyEmail && current_user_id.is_none() {
            return Err(DomainError::Unauthorized(
                "Войдите в аккаунт для подтверждения электронной почты".into(),
            ));
        }

        // NFR10: атомарная проверка лимита 5 OTP / 10 мин + инвалидация прежних + вставка нового.
        let since = Utc::now() - Duration::minutes(10);
        let code = self.crypto.generate_otp_code();
        let code_hash = self.crypto.hash_secret(code.as_str());
        let expires_at = Utc::now() + Duration::minutes(OTP_TTL_MINUTES);

        self.repo
            .create_email_otp_rate_limited(
                &email,
                purpose,
                current_user_id,
                &code_hash,
                expires_at,
                since,
                OTP_RATE_LIMIT_PER_EMAIL_10M,
            )
            .await?;

        self.email_sender.send_otp(&email, &code, purpose).await?;

        Ok(RequestOtpResult {
            expires_in_seconds: OTP_TTL_MINUTES * 60,
            sandbox_code: if self.dev_sandbox {
                Some(code.as_str().to_string())
            } else {
                None
            },
        })
    }

    #[allow(clippy::too_many_arguments)]
    pub async fn verify_email_otp_login(
        &self,
        email: Email,
        code: OtpCode,
        display_name: Option<String>,
        consent_pdn: bool,
        consent_marketing: bool,
        entry_point: &str,
        ip_hash: Option<&str>,
        user_agent_hash: Option<&str>,
    ) -> Result<LoginResult, DomainError> {
        self.consume_otp_strict(&email, OtpPurpose::Login, None, &code)
            .await?;

        let existing = self.repo.find_user_by_email(&email).await?;
        match existing {
            Some(user) => {
                if user.is_blocked {
                    return Err(DomainError::Forbidden(
                        "Аккаунт заблокирован модератором платформы".into(),
                    ));
                }
                if user.email_verified_at.is_none() {
                    return Err(DomainError::Conflict(
                        "Электронная почта не подтверждена в этом аккаунте".into(),
                    ));
                }
                let session_token = self.issue_session(user.id, user_agent_hash).await?;
                Ok(LoginResult {
                    user,
                    session_token,
                    is_new_user: false,
                })
            }
            None => {
                if !consent_pdn {
                    return Err(DomainError::Validation(
                        "Для регистрации подтвердите согласие на обработку персональных данных (152-ФЗ)".into(),
                    ));
                }
                let clean_name = display_name
                    .map(|s| s.trim().to_string())
                    .filter(|s| !s.is_empty())
                    .unwrap_or_else(|| {
                        email
                            .as_str()
                            .split('@')
                            .next()
                            .unwrap_or("Пользователь")
                            .to_string()
                    });
                if clean_name.chars().count() > 80 {
                    return Err(DomainError::Validation(
                        "Имя не должно превышать 80 символов".into(),
                    ));
                }

                let raw_session = self.crypto.generate_session_token();
                let session_hash = self.crypto.hash_secret(&raw_session);
                let input = AtomicRegisterInput {
                    display_name: clean_name,
                    email: Some(email.clone()),
                    email_verified: true,
                    role: UserRole::User,
                    provider: AuthProvider::Email,
                    provider_user_id: email.as_str().to_string(),
                    provider_username: None,
                    document_version: DEFAULT_PDN_DOC_VERSION.to_string(),
                    entry_point: entry_point.to_string(),
                    consent_marketing,
                    ip_hash: ip_hash.map(ToString::to_string),
                    session_token_hash: session_hash,
                    user_agent_hash: user_agent_hash.map(ToString::to_string),
                    session_expires_at: Utc::now() + Duration::days(SESSION_TTL_DAYS),
                };

                let (user, _session_id) = self.repo.register_user_atomic(&input).await?;
                Ok(LoginResult {
                    user,
                    session_token: raw_session,
                    is_new_user: true,
                })
            }
        }
    }

    pub async fn confirm_user_email(
        &self,
        user_id: UserId,
        email: Email,
        code: OtpCode,
    ) -> Result<User, DomainError> {
        self.consume_otp_strict(&email, OtpPurpose::VerifyEmail, Some(user_id), &code)
            .await?;

        if let Some(other) = self.repo.find_user_by_email(&email).await? {
            if other.id != user_id {
                return Err(DomainError::Conflict(
                    "Этот адрес электронной почты уже привязан к другому аккаунту".into(),
                ));
            }
        }

        self.repo.update_user_verified_email(user_id, &email).await
    }

    #[allow(clippy::too_many_arguments)]
    pub async fn login_with_provider(
        &self,
        provider: AuthProvider,
        provider_user_id: &str,
        provider_username: Option<&str>,
        display_name: &str,
        email: Option<&Email>,
        provider_email_verified: bool,
        consent_pdn: bool,
        consent_marketing: bool,
        entry_point: &str,
        ip_hash: Option<&str>,
        user_agent_hash: Option<&str>,
    ) -> Result<LoginResult, DomainError> {
        if provider_user_id.trim().is_empty() {
            return Err(DomainError::Validation(
                "Отсутствует идентификатор пользователя провайдера".into(),
            ));
        }

        if let Some(user) = self
            .repo
            .find_user_by_provider(provider, provider_user_id)
            .await?
        {
            if user.is_blocked {
                return Err(DomainError::Forbidden(
                    "Аккаунт заблокирован модератором платформы".into(),
                ));
            }
            let session_token = self.issue_session(user.id, user_agent_hash).await?;
            return Ok(LoginResult {
                user,
                session_token,
                is_new_user: false,
            });
        }

        // Связывание OAuth с существующим аккаунтом по email допускается строго при двусторонне подтверждённой почте.
        if let Some(em) = email {
            if let Some(found) = self.repo.find_user_by_email(em).await? {
                if !provider_email_verified || found.email_verified_at.is_none() {
                    return Err(DomainError::Conflict(
                        "Аккаунт с этой почтой уже существует. Войдите по одноразовому коду на почту".into(),
                    ));
                }
                if found.is_blocked {
                    return Err(DomainError::Forbidden(
                        "Аккаунт заблокирован модератором платформы".into(),
                    ));
                }
                self.repo
                    .link_provider_identity(
                        found.id,
                        provider,
                        provider_user_id,
                        provider_username,
                    )
                    .await?;
                let session_token = self.issue_session(found.id, user_agent_hash).await?;
                return Ok(LoginResult {
                    user: found,
                    session_token,
                    is_new_user: false,
                });
            }
        }

        if !consent_pdn {
            return Err(DomainError::Validation(
                "Для регистрации подтвердите согласие на обработку персональных данных (152-ФЗ)".into(),
            ));
        }

        let clean_name = display_name.trim();
        let final_name = if clean_name.is_empty() {
            "Пользователь"
        } else {
            clean_name
        };

        // Защита от предзахвата аккаунта: неподтверждённый email провайдера никогда не пишется в users.email.
        let verified_email = if provider_email_verified {
            email.cloned()
        } else {
            None
        };
        let raw_session = self.crypto.generate_session_token();
        let session_hash = self.crypto.hash_secret(&raw_session);
        let input = AtomicRegisterInput {
            display_name: final_name.to_string(),
            email: verified_email,
            email_verified: email.is_some() && provider_email_verified,
            role: UserRole::User,
            provider,
            provider_user_id: provider_user_id.to_string(),
            provider_username: provider_username.map(ToString::to_string),
            document_version: DEFAULT_PDN_DOC_VERSION.to_string(),
            entry_point: entry_point.to_string(),
            consent_marketing,
            ip_hash: ip_hash.map(ToString::to_string),
            session_token_hash: session_hash,
            user_agent_hash: user_agent_hash.map(ToString::to_string),
            session_expires_at: Utc::now() + Duration::days(SESSION_TTL_DAYS),
        };

        let (user, _session_id) = self.repo.register_user_atomic(&input).await?;
        Ok(LoginResult {
            user,
            session_token: raw_session,
            is_new_user: true,
        })
    }

    pub async fn authenticate_session(
        &self,
        raw_token: &str,
    ) -> Result<Option<AuthenticatedPrincipal>, DomainError> {
        if raw_token.trim().is_empty() {
            return Ok(None);
        }
        let token_hash = self.crypto.hash_secret(raw_token);
        let Some((session_id, user)) = self.repo.find_session_user(&token_hash).await? else {
            return Ok(None);
        };
        if user.is_blocked {
            return Err(DomainError::Forbidden(
                "Аккаунт заблокирован модератором платформы".into(),
            ));
        }
        Ok(Some(AuthenticatedPrincipal {
            user,
            session_id: Some(session_id),
            api_token_id: None,
            api_token_scopes: None,
        }))
    }

    pub async fn authenticate_api_token(
        &self,
        raw_token: &str,
    ) -> Result<Option<AuthenticatedPrincipal>, DomainError> {
        if !raw_token.starts_with("mp_live_") {
            return Ok(None);
        }
        let token_hash = self.crypto.hash_secret(raw_token);
        let Some((token_id, user, scopes)) = self.repo.find_api_token_user(&token_hash).await? else {
            return Ok(None);
        };
        if user.is_blocked {
            return Err(DomainError::Forbidden(
                "Аккаунт заблокирован модератором платформы".into(),
            ));
        }
        Ok(Some(AuthenticatedPrincipal {
            user,
            session_id: None,
            api_token_id: Some(token_id),
            api_token_scopes: Some(scopes),
        }))
    }

    /// Назначает роль оператора строго в тестовом режиме DEV_SANDBOX=1 (для CI и E2E).
    pub async fn promote_sandbox_operator(&self, user_id: UserId) -> Result<User, DomainError> {
        if !self.dev_sandbox {
            return Err(DomainError::Forbidden(
                "Недостаточно прав для смены роли".into(),
            ));
        }
        self.repo.set_user_role(user_id, UserRole::Operator).await
    }

    pub async fn logout(&self, session_id: Uuid) -> Result<(), DomainError> {
        self.repo.revoke_session(session_id).await
    }

    pub async fn record_consent(
        &self,
        user_id: UserId,
        consent_type: ConsentType,
        entry_point: &str,
        granted: bool,
        ip_hash: Option<&str>,
    ) -> Result<ConsentRecord, DomainError> {
        self.repo
            .record_consent(
                user_id,
                consent_type,
                DEFAULT_PDN_DOC_VERSION,
                entry_point,
                granted,
                ip_hash,
            )
            .await
    }

    pub async fn list_consents(&self, user_id: UserId) -> Result<Vec<ConsentRecord>, DomainError> {
        self.repo.list_consents(user_id).await
    }

    async fn issue_session(
        &self,
        user_id: UserId,
        user_agent_hash: Option<&str>,
    ) -> Result<String, DomainError> {
        let raw_token = self.crypto.generate_session_token();
        let token_hash = self.crypto.hash_secret(&raw_token);
        let expires_at = Utc::now() + Duration::days(SESSION_TTL_DAYS);
        self.repo
            .create_session(user_id, &token_hash, user_agent_hash, expires_at)
            .await?;
        Ok(raw_token)
    }

    async fn consume_otp_strict(
        &self,
        email: &Email,
        purpose: OtpPurpose,
        expected_user_id: Option<UserId>,
        code: &OtpCode,
    ) -> Result<(), DomainError> {
        let expected_hash = self.crypto.hash_secret(code.as_str());
        match self
            .repo
            .verify_and_consume_otp_atomic(
                email,
                purpose,
                expected_user_id,
                &expected_hash,
                OTP_MAX_ATTEMPTS,
            )
            .await?
        {
            OtpConsumeOutcome::Consumed => Ok(()),
            OtpConsumeOutcome::NotFoundOrExpired => Err(DomainError::Validation(
                "Код не найден или устарел. Запросите новый код".into(),
            )),
            OtpConsumeOutcome::WrongUser => Err(DomainError::Forbidden(
                "Код подтверждения относится к другому аккаунту".into(),
            )),
            OtpConsumeOutcome::MaxAttemptsExceeded => Err(DomainError::RateLimited),
            OtpConsumeOutcome::InvalidCode => {
                Err(DomainError::Validation("Неверный код подтверждения".into()))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use async_trait::async_trait;
    use master_platform_domain::identity::OtpChallenge;
    use std::sync::Mutex;

    struct StubCrypto;
    impl CryptoPort for StubCrypto {
        fn generate_session_token(&self) -> String {
            "tok_test_session_123".to_string()
        }
        fn generate_otp_code(&self) -> OtpCode {
            OtpCode::parse("123456").unwrap()
        }
        fn hash_secret(&self, raw: &str) -> String {
            format!("hash:{raw}")
        }
        fn verify_secret_hash(&self, raw: &str, expected_hash: &str) -> bool {
            format!("hash:{raw}") == expected_hash
        }
    }

    struct StubEmail;
    #[async_trait]
    impl EmailSenderPort for StubEmail {
        async fn send_otp(
            &self,
            _to: &Email,
            _code: &OtpCode,
            _purpose: OtpPurpose,
        ) -> Result<(), DomainError> {
            Ok(())
        }
    }

    #[derive(Default)]
    struct MemIdentityRepo {
        users: Mutex<Vec<User>>,
        otps: Mutex<Vec<(OtpChallenge, chrono::DateTime<Utc>)>>,
        consents: Mutex<Vec<ConsentRecord>>,
    }

    #[async_trait]
    impl IdentityRepo for MemIdentityRepo {
        async fn find_user_by_id(&self, user_id: UserId) -> Result<Option<User>, DomainError> {
            Ok(self.users.lock().unwrap().iter().find(|u| u.id == user_id).cloned())
        }
        async fn find_user_by_email(&self, email: &Email) -> Result<Option<User>, DomainError> {
            Ok(self
                .users
                .lock()
                .unwrap()
                .iter()
                .find(|u| u.email.as_ref() == Some(email))
                .cloned())
        }
        async fn find_user_by_provider(
            &self,
            _provider: AuthProvider,
            _provider_user_id: &str,
        ) -> Result<Option<User>, DomainError> {
            Ok(None)
        }
        async fn create_user(
            &self,
            display_name: &str,
            email: Option<&Email>,
            email_verified: bool,
            role: UserRole,
        ) -> Result<User, DomainError> {
            let user = User {
                id: UserId(Uuid::now_v7()),
                display_name: display_name.to_string(),
                email: email.cloned(),
                email_verified_at: if email_verified { Some(Utc::now()) } else { None },
                phone: None,
                role,
                is_blocked: false,
                created_at: Utc::now(),
            };
            self.users.lock().unwrap().push(user.clone());
            Ok(user)
        }
        async fn register_user_atomic(
            &self,
            input: &AtomicRegisterInput,
        ) -> Result<(User, Uuid), DomainError> {
            let user = self
                .create_user(
                    &input.display_name,
                    input.email.as_ref(),
                    input.email_verified,
                    input.role,
                )
                .await?;
            self.record_consent(
                user.id,
                ConsentType::Pdn152Fz,
                &input.document_version,
                &input.entry_point,
                true,
                input.ip_hash.as_deref(),
            )
            .await?;
            if input.consent_marketing {
                self.record_consent(
                    user.id,
                    ConsentType::MarketingAnnouncements,
                    &input.document_version,
                    &input.entry_point,
                    true,
                    input.ip_hash.as_deref(),
                )
                .await?;
            }
            Ok((user, Uuid::now_v7()))
        }
        async fn link_provider_identity(
            &self,
            _user_id: UserId,
            _provider: AuthProvider,
            _provider_user_id: &str,
            _provider_username: Option<&str>,
        ) -> Result<(), DomainError> {
            Ok(())
        }
        async fn update_user_verified_email(
            &self,
            user_id: UserId,
            email: &Email,
        ) -> Result<User, DomainError> {
            let mut users = self.users.lock().unwrap();
            let u = users.iter_mut().find(|u| u.id == user_id).unwrap();
            u.email = Some(email.clone());
            u.email_verified_at = Some(Utc::now());
            Ok(u.clone())
        }
        async fn create_session(
            &self,
            _user_id: UserId,
            _token_hash: &str,
            _user_agent_hash: Option<&str>,
            _expires_at: chrono::DateTime<Utc>,
        ) -> Result<Uuid, DomainError> {
            Ok(Uuid::now_v7())
        }
        async fn find_session_user(
            &self,
            _token_hash: &str,
        ) -> Result<Option<(Uuid, User)>, DomainError> {
            Ok(None)
        }
        async fn revoke_session(&self, _session_id: Uuid) -> Result<(), DomainError> {
            Ok(())
        }
        async fn find_api_token_user(
            &self,
            _token_hash: &str,
        ) -> Result<Option<(Uuid, User, Vec<String>)>, DomainError> {
            Ok(None)
        }
        async fn set_user_role(&self, user_id: UserId, role: UserRole) -> Result<User, DomainError> {
            let mut users = self.users.lock().unwrap();
            let u = users.iter_mut().find(|u| u.id == user_id).unwrap();
            u.role = role;
            Ok(u.clone())
        }
        async fn create_email_otp_rate_limited(
            &self,
            email: &Email,
            purpose: OtpPurpose,
            user_id: Option<UserId>,
            code_hash: &str,
            expires_at: chrono::DateTime<Utc>,
            rate_window_since: chrono::DateTime<Utc>,
            max_per_window: i64,
        ) -> Result<Uuid, DomainError> {
            let mut guard = self.otps.lock().unwrap();
            let recent = guard
                .iter()
                .filter(|(o, created)| &o.email == email && *created >= rate_window_since)
                .count() as i64;
            if recent >= max_per_window {
                return Err(DomainError::RateLimited);
            }
            for (o, _) in guard.iter_mut() {
                if &o.email == email && o.purpose == purpose && o.consumed_at.is_none() {
                    o.consumed_at = Some(Utc::now());
                }
            }
            let id = Uuid::now_v7();
            guard.push((
                OtpChallenge {
                    id,
                    email: email.clone(),
                    purpose,
                    user_id,
                    code_hash: code_hash.to_string(),
                    attempts: 0,
                    expires_at,
                    consumed_at: None,
                },
                Utc::now(),
            ));
            Ok(id)
        }
        async fn verify_and_consume_otp_atomic(
            &self,
            email: &Email,
            purpose: OtpPurpose,
            expected_user_id: Option<UserId>,
            expected_code_hash: &str,
            max_attempts: i32,
        ) -> Result<OtpConsumeOutcome, DomainError> {
            let mut guard = self.otps.lock().unwrap();
            let Some((o, _)) = guard
                .iter_mut()
                .rev()
                .find(|(o, _)| &o.email == email && o.purpose == purpose && o.consumed_at.is_none())
            else {
                return Ok(OtpConsumeOutcome::NotFoundOrExpired);
            };
            if o.expires_at <= Utc::now() {
                return Ok(OtpConsumeOutcome::NotFoundOrExpired);
            }
            if let Some(uid) = expected_user_id {
                if o.user_id != Some(uid) {
                    return Ok(OtpConsumeOutcome::WrongUser);
                }
            }
            if o.attempts >= max_attempts {
                return Ok(OtpConsumeOutcome::MaxAttemptsExceeded);
            }
            if o.code_hash != expected_code_hash {
                o.attempts += 1;
                return Ok(OtpConsumeOutcome::InvalidCode);
            }
            o.consumed_at = Some(Utc::now());
            Ok(OtpConsumeOutcome::Consumed)
        }
        async fn record_consent(
            &self,
            user_id: UserId,
            consent_type: ConsentType,
            document_version: &str,
            entry_point: &str,
            granted: bool,
            _ip_hash: Option<&str>,
        ) -> Result<ConsentRecord, DomainError> {
            let rec = ConsentRecord {
                id: Uuid::now_v7(),
                user_id,
                consent_type,
                document_version: document_version.to_string(),
                entry_point: entry_point.to_string(),
                granted,
                created_at: Utc::now(),
            };
            self.consents.lock().unwrap().push(rec.clone());
            Ok(rec)
        }
        async fn list_consents(&self, user_id: UserId) -> Result<Vec<ConsentRecord>, DomainError> {
            Ok(self
                .consents
                .lock()
                .unwrap()
                .iter()
                .filter(|c| c.user_id == user_id)
                .cloned()
                .collect())
        }
    }

    #[tokio::test]
    async fn email_otp_enforces_per_email_limit_attempts_and_atomic_152fz_consent() {
        let repo = Arc::new(MemIdentityRepo::default());
        let svc = IdentityService::new(repo.clone(), Arc::new(StubEmail), Arc::new(StubCrypto), true);
        let email = Email::parse("anna@master.ru").unwrap();

        let req = svc.request_email_otp(email.clone(), OtpPurpose::Login, None).await.unwrap();
        assert_eq!(req.sandbox_code.as_deref(), Some("123456"));

        for _ in 0..5 {
            let err = svc
                .verify_email_otp_login(
                    email.clone(),
                    OtpCode::parse("000000").unwrap(),
                    Some("Анна".into()),
                    true,
                    false,
                    "email_otp_registration",
                    None,
                    None,
                )
                .await
                .unwrap_err();
            assert!(matches!(err, DomainError::Validation(_)));
        }
        let locked = svc
            .verify_email_otp_login(
                email.clone(),
                OtpCode::parse("123456").unwrap(),
                Some("Анна".into()),
                true,
                false,
                "email_otp_registration",
                None,
                None,
            )
            .await
            .unwrap_err();
        assert!(matches!(locked, DomainError::RateLimited));

        // Новый код без согласия 152-ФЗ -> Validation.
        svc.request_email_otp(email.clone(), OtpPurpose::Login, None).await.unwrap();
        let no_consent = svc
            .verify_email_otp_login(
                email.clone(),
                OtpCode::parse("123456").unwrap(),
                Some("Анна".into()),
                false,
                false,
                "email_otp_registration",
                None,
                None,
            )
            .await
            .unwrap_err();
        assert!(matches!(no_consent, DomainError::Validation(_)));

        // Новый код с согласием 152-ФЗ -> успех + 2 записи с entry_point.
        svc.request_email_otp(email.clone(), OtpPurpose::Login, None).await.unwrap();
        let ok = svc
            .verify_email_otp_login(
                email.clone(),
                OtpCode::parse("123456").unwrap(),
                Some("Анна".into()),
                true,
                true,
                "email_otp_registration",
                None,
                None,
            )
            .await
            .unwrap();
        assert!(ok.is_new_user);
        let consents = svc.list_consents(ok.user.id).await.unwrap();
        assert_eq!(consents.len(), 2);
        assert_eq!(consents[0].entry_point, "email_otp_registration");

        // Ещё 2 запроса (всего 5 за 10 мин) -> 6-й должен вернуть RateLimited.
        svc.request_email_otp(email.clone(), OtpPurpose::Login, None).await.unwrap();
        svc.request_email_otp(email.clone(), OtpPurpose::Login, None).await.unwrap();
        let rate_limited = svc
            .request_email_otp(email.clone(), OtpPurpose::Login, None)
            .await
            .unwrap_err();
        assert!(matches!(rate_limited, DomainError::RateLimited));
    }

    #[tokio::test]
    async fn unverified_oauth_email_is_never_stored_on_user_preventing_pre_hijack() {
        let repo = Arc::new(MemIdentityRepo::default());
        let svc = IdentityService::new(repo.clone(), Arc::new(StubEmail), Arc::new(StubCrypto), true);
        let victim_email = Email::parse("victim@example.ru").unwrap();

        let oauth_res = svc
            .login_with_provider(
                AuthProvider::Vk,
                "attacker-vk-id",
                None,
                "Attacker",
                Some(&victim_email),
                false,
                true,
                false,
                "oauth_vk",
                None,
                None,
            )
            .await
            .unwrap();
        assert!(oauth_res.user.email.is_none());
        assert!(oauth_res.user.email_verified_at.is_none());

        // Настоящий владелец почты входит по OTP и получает отдельный чистый аккаунт.
        svc.request_email_otp(victim_email.clone(), OtpPurpose::Login, None)
            .await
            .unwrap();
        let victim_res = svc
            .verify_email_otp_login(
                victim_email.clone(),
                OtpCode::parse("123456").unwrap(),
                Some("Жертва".into()),
                true,
                false,
                "email_otp_login",
                None,
                None,
            )
            .await
            .unwrap();
        assert!(victim_res.is_new_user);
        assert_ne!(victim_res.user.id, oauth_res.user.id);
    }
}
