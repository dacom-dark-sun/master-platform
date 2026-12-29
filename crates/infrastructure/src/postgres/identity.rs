use async_trait::async_trait;
use chrono::{DateTime, Utc};
use master_platform_domain::identity::{
    AuthProvider, ConsentRecord, ConsentType, Email, IdentityRepo, OtpChallenge, OtpPurpose, User,
    UserRole,
};
use master_platform_domain::{DomainError, UserId};
use sqlx::{PgPool, Row};
use uuid::Uuid;

#[derive(Clone)]
pub struct PgIdentityRepo {
    pool: PgPool,
}

impl PgIdentityRepo {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }

    fn map_user(row: &sqlx::postgres::PgRow) -> Result<User, DomainError> {
        let email_raw: Option<String> = row.try_get("email").map_err(map_sqlx_err)?;
        let email = match email_raw {
            Some(s) => Some(Email::parse(&s)?),
            None => None,
        };
        let role_raw: String = row.try_get("role").map_err(map_sqlx_err)?;
        Ok(User {
            id: UserId(row.try_get("id").map_err(map_sqlx_err)?),
            display_name: row.try_get("display_name").map_err(map_sqlx_err)?,
            email,
            email_verified_at: row.try_get("email_verified_at").map_err(map_sqlx_err)?,
            phone: row.try_get("phone").map_err(map_sqlx_err)?,
            role: UserRole::parse(&role_raw),
            is_blocked: row.try_get("is_blocked").map_err(map_sqlx_err)?,
            created_at: row.try_get("created_at").map_err(map_sqlx_err)?,
        })
    }
}

fn map_sqlx_err(err: sqlx::Error) -> DomainError {
    tracing::error!(error = %err, "postgres identity repository error");
    if let sqlx::Error::Database(db_err) = &err {
        if db_err.code().as_deref() == Some("23505") {
            return DomainError::Conflict("Запись с такими данными уже существует".into());
        }
    }
    DomainError::Internal("Ошибка хранилища данных".into())
}

#[async_trait]
impl IdentityRepo for PgIdentityRepo {
    async fn find_user_by_id(&self, user_id: UserId) -> Result<Option<User>, DomainError> {
        let row = sqlx::query(
            "SELECT id, display_name, email, email_verified_at, phone, role, is_blocked, created_at
             FROM users WHERE id = $1",
        )
        .bind(user_id.0)
        .fetch_optional(&self.pool)
        .await
        .map_err(map_sqlx_err)?;
        row.as_ref().map(Self::map_user).transpose()
    }

    async fn find_user_by_email(&self, email: &Email) -> Result<Option<User>, DomainError> {
        let row = sqlx::query(
            "SELECT id, display_name, email, email_verified_at, phone, role, is_blocked, created_at
             FROM users WHERE email = $1",
        )
        .bind(email.as_str())
        .fetch_optional(&self.pool)
        .await
        .map_err(map_sqlx_err)?;
        row.as_ref().map(Self::map_user).transpose()
    }

    async fn find_user_by_provider(
        &self,
        provider: AuthProvider,
        provider_user_id: &str,
    ) -> Result<Option<User>, DomainError> {
        let row = sqlx::query(
            "SELECT u.id, u.display_name, u.email, u.email_verified_at, u.phone, u.role, u.is_blocked, u.created_at
             FROM auth_identities ai
             JOIN users u ON u.id = ai.user_id
             WHERE ai.provider = $1 AND ai.provider_user_id = $2",
        )
        .bind(provider.as_str())
        .bind(provider_user_id)
        .fetch_optional(&self.pool)
        .await
        .map_err(map_sqlx_err)?;
        row.as_ref().map(Self::map_user).transpose()
    }

    async fn create_user(
        &self,
        display_name: &str,
        email: Option<&Email>,
        email_verified: bool,
        role: UserRole,
    ) -> Result<User, DomainError> {
        let id = Uuid::now_v7();
        let verified_at: Option<DateTime<Utc>> = if email_verified { Some(Utc::now()) } else { None };
        let row = sqlx::query(
            "INSERT INTO users (id, display_name, email, email_verified_at, role)
             VALUES ($1, $2, $3, $4, $5)
             RETURNING id, display_name, email, email_verified_at, phone, role, is_blocked, created_at",
        )
        .bind(id)
        .bind(display_name)
        .bind(email.map(Email::as_str))
        .bind(verified_at)
        .bind(role.as_str())
        .fetch_one(&self.pool)
        .await
        .map_err(map_sqlx_err)?;
        Self::map_user(&row)
    }

    async fn link_provider_identity(
        &self,
        user_id: UserId,
        provider: AuthProvider,
        provider_user_id: &str,
        provider_username: Option<&str>,
    ) -> Result<(), DomainError> {
        sqlx::query(
            "INSERT INTO auth_identities (id, user_id, provider, provider_user_id, provider_username)
             VALUES ($1, $2, $3, $4, $5)
             ON CONFLICT (provider, provider_user_id) DO NOTHING",
        )
        .bind(Uuid::now_v7())
        .bind(user_id.0)
        .bind(provider.as_str())
        .bind(provider_user_id)
        .bind(provider_username)
        .execute(&self.pool)
        .await
        .map_err(map_sqlx_err)?;
        Ok(())
    }

    async fn update_user_verified_email(
        &self,
        user_id: UserId,
        email: &Email,
    ) -> Result<User, DomainError> {
        let row = sqlx::query(
            "UPDATE users
             SET email = $2, email_verified_at = now(), updated_at = now()
             WHERE id = $1
             RETURNING id, display_name, email, email_verified_at, phone, role, is_blocked, created_at",
        )
        .bind(user_id.0)
        .bind(email.as_str())
        .fetch_one(&self.pool)
        .await
        .map_err(map_sqlx_err)?;
        Self::map_user(&row)
    }

    async fn create_session(
        &self,
        user_id: UserId,
        token_hash: &str,
        user_agent_hash: Option<&str>,
        expires_at: DateTime<Utc>,
    ) -> Result<Uuid, DomainError> {
        let id = Uuid::now_v7();
        sqlx::query(
            "INSERT INTO sessions (id, user_id, token_hash, user_agent_hash, expires_at)
             VALUES ($1, $2, $3, $4, $5)",
        )
        .bind(id)
        .bind(user_id.0)
        .bind(token_hash)
        .bind(user_agent_hash)
        .bind(expires_at)
        .execute(&self.pool)
        .await
        .map_err(map_sqlx_err)?;
        Ok(id)
    }

    async fn find_session_user(
        &self,
        token_hash: &str,
    ) -> Result<Option<(Uuid, User)>, DomainError> {
        let row = sqlx::query(
            "SELECT s.id AS session_id, u.id, u.display_name, u.email, u.email_verified_at,
                    u.phone, u.role, u.is_blocked, u.created_at
             FROM sessions s
             JOIN users u ON u.id = s.user_id
             WHERE s.token_hash = $1 AND s.revoked_at IS NULL AND s.expires_at > now()",
        )
        .bind(token_hash)
        .fetch_optional(&self.pool)
        .await
        .map_err(map_sqlx_err)?;

        let Some(r) = row else {
            return Ok(None);
        };
        let session_id: Uuid = r.try_get("session_id").map_err(map_sqlx_err)?;
        let user = Self::map_user(&r)?;
        Ok(Some((session_id, user)))
    }

    async fn revoke_session(&self, session_id: Uuid) -> Result<(), DomainError> {
        sqlx::query("UPDATE sessions SET revoked_at = now() WHERE id = $1")
            .bind(session_id)
            .execute(&self.pool)
            .await
            .map_err(map_sqlx_err)?;
        Ok(())
    }

    async fn find_api_token_user(
        &self,
        token_hash: &str,
    ) -> Result<Option<(User, Vec<String>)>, DomainError> {
        let row = sqlx::query(
            "SELECT t.id AS token_id, t.scopes, u.id, u.display_name, u.email, u.email_verified_at,
                    u.phone, u.role, u.is_blocked, u.created_at
             FROM api_tokens t
             JOIN users u ON u.id = t.user_id
             WHERE t.token_hash = $1 AND t.revoked_at IS NULL",
        )
        .bind(token_hash)
        .fetch_optional(&self.pool)
        .await
        .map_err(map_sqlx_err)?;

        let Some(r) = row else {
            return Ok(None);
        };
        let token_id: Uuid = r.try_get("token_id").map_err(map_sqlx_err)?;
        let scopes: Vec<String> = r.try_get("scopes").map_err(map_sqlx_err)?;
        let user = Self::map_user(&r)?;
        let _ = sqlx::query("UPDATE api_tokens SET last_used_at = now() WHERE id = $1")
            .bind(token_id)
            .execute(&self.pool)
            .await;
        Ok(Some((user, scopes)))
    }

    async fn create_email_otp(
        &self,
        email: &Email,
        purpose: OtpPurpose,
        user_id: Option<UserId>,
        code_hash: &str,
        expires_at: DateTime<Utc>,
    ) -> Result<Uuid, DomainError> {
        let id = Uuid::now_v7();
        sqlx::query(
            "INSERT INTO email_otps (id, email, purpose, user_id, code_hash, expires_at)
             VALUES ($1, $2, $3, $4, $5, $6)",
        )
        .bind(id)
        .bind(email.as_str())
        .bind(purpose.as_str())
        .bind(user_id.map(|u| u.0))
        .bind(code_hash)
        .bind(expires_at)
        .execute(&self.pool)
        .await
        .map_err(map_sqlx_err)?;
        Ok(id)
    }

    async fn find_latest_active_otp(
        &self,
        email: &Email,
        purpose: OtpPurpose,
    ) -> Result<Option<OtpChallenge>, DomainError> {
        let row = sqlx::query(
            "SELECT id, email, purpose, user_id, code_hash, attempts, expires_at, consumed_at
             FROM email_otps
             WHERE email = $1 AND purpose = $2 AND consumed_at IS NULL
             ORDER BY created_at DESC
             LIMIT 1",
        )
        .bind(email.as_str())
        .bind(purpose.as_str())
        .fetch_optional(&self.pool)
        .await
        .map_err(map_sqlx_err)?;

        let Some(r) = row else {
            return Ok(None);
        };
        let em: String = r.try_get("email").map_err(map_sqlx_err)?;
        let purpose_str: String = r.try_get("purpose").map_err(map_sqlx_err)?;
        let uid: Option<Uuid> = r.try_get("user_id").map_err(map_sqlx_err)?;
        Ok(Some(OtpChallenge {
            id: r.try_get("id").map_err(map_sqlx_err)?,
            email: Email::parse(&em)?,
            purpose: if purpose_str == "verify_email" {
                OtpPurpose::VerifyEmail
            } else {
                OtpPurpose::Login
            },
            user_id: uid.map(UserId),
            code_hash: r.try_get("code_hash").map_err(map_sqlx_err)?,
            attempts: r.try_get("attempts").map_err(map_sqlx_err)?,
            expires_at: r.try_get("expires_at").map_err(map_sqlx_err)?,
            consumed_at: r.try_get("consumed_at").map_err(map_sqlx_err)?,
        }))
    }

    async fn increment_otp_attempts(&self, otp_id: Uuid) -> Result<(), DomainError> {
        sqlx::query("UPDATE email_otps SET attempts = attempts + 1 WHERE id = $1")
            .bind(otp_id)
            .execute(&self.pool)
            .await
            .map_err(map_sqlx_err)?;
        Ok(())
    }

    async fn mark_otp_consumed(&self, otp_id: Uuid) -> Result<(), DomainError> {
        sqlx::query("UPDATE email_otps SET consumed_at = now() WHERE id = $1")
            .bind(otp_id)
            .execute(&self.pool)
            .await
            .map_err(map_sqlx_err)?;
        Ok(())
    }

    async fn record_consent(
        &self,
        user_id: UserId,
        consent_type: ConsentType,
        document_version: &str,
        granted: bool,
        ip_hash: Option<&str>,
    ) -> Result<ConsentRecord, DomainError> {
        let id = Uuid::now_v7();
        let row = sqlx::query(
            "INSERT INTO consent_audit_log (id, user_id, consent_type, document_version, granted, ip_hash)
             VALUES ($1, $2, $3, $4, $5, $6)
             RETURNING id, user_id, consent_type, document_version, granted, created_at",
        )
        .bind(id)
        .bind(user_id.0)
        .bind(consent_type.as_str())
        .bind(document_version)
        .bind(granted)
        .bind(ip_hash)
        .fetch_one(&self.pool)
        .await
        .map_err(map_sqlx_err)?;

        let ct: String = row.try_get("consent_type").map_err(map_sqlx_err)?;
        Ok(ConsentRecord {
            id: row.try_get("id").map_err(map_sqlx_err)?,
            user_id: UserId(row.try_get("user_id").map_err(map_sqlx_err)?),
            consent_type: ConsentType::parse(&ct)?,
            document_version: row.try_get("document_version").map_err(map_sqlx_err)?,
            granted: row.try_get("granted").map_err(map_sqlx_err)?,
            created_at: row.try_get("created_at").map_err(map_sqlx_err)?,
        })
    }

    async fn list_consents(&self, user_id: UserId) -> Result<Vec<ConsentRecord>, DomainError> {
        let rows = sqlx::query(
            "SELECT id, user_id, consent_type, document_version, granted, created_at
             FROM consent_audit_log
             WHERE user_id = $1
             ORDER BY created_at DESC
             LIMIT 50",
        )
        .bind(user_id.0)
        .fetch_all(&self.pool)
        .await
        .map_err(map_sqlx_err)?;

        let mut out = Vec::with_capacity(rows.len());
        for row in rows {
            let ct: String = row.try_get("consent_type").map_err(map_sqlx_err)?;
            out.push(ConsentRecord {
                id: row.try_get("id").map_err(map_sqlx_err)?,
                user_id: UserId(row.try_get("user_id").map_err(map_sqlx_err)?),
                consent_type: ConsentType::parse(&ct)?,
                document_version: row.try_get("document_version").map_err(map_sqlx_err)?,
                granted: row.try_get("granted").map_err(map_sqlx_err)?,
                created_at: row.try_get("created_at").map_err(map_sqlx_err)?,
            });
        }
        Ok(out)
    }
}
