//! Срез operator (E08): модерация, жалобы, удаление ПДн по 152-ФЗ и агент-готовые API-токены.

use master_platform_domain::identity::CryptoPort;
use master_platform_domain::operator::{
    AbuseReport, AbuseReportPage, AbuseReportStatus, AnonymizeUserResult, ApiTokenMeta,
    AuditLogPage, CreateAbuseReportInput, CreateApiTokenInput, CreatedApiToken, JobsHealthSummary,
    ModerateMasterInput, ModeratedMasterSummary, OperatorCursor, OperatorRepoPort,
    ResolveAbuseReportInput,
};
use master_platform_domain::showcase::MediaStoragePort;
use master_platform_domain::{DomainError, MasterId, UserId};
use std::sync::Arc;
use uuid::Uuid;

pub struct OperatorService {
    repo: Arc<dyn OperatorRepoPort>,
    crypto: Arc<dyn CryptoPort>,
    media_storage: Arc<dyn MediaStoragePort>,
}

impl OperatorService {
    pub fn new(
        repo: Arc<dyn OperatorRepoPort>,
        crypto: Arc<dyn CryptoPort>,
        media_storage: Arc<dyn MediaStoragePort>,
    ) -> Self {
        Self {
            repo,
            crypto,
            media_storage,
        }
    }

    pub async fn submit_abuse_report(
        &self,
        reporter_user_id: UserId,
        input: CreateAbuseReportInput,
    ) -> Result<AbuseReport, DomainError> {
        let details = input.validate()?;
        self.repo
            .create_abuse_report(
                reporter_user_id,
                input.target_master_id,
                input.announcement_id,
                input.reason,
                &details,
            )
            .await
    }

    pub async fn list_abuse_reports(
        &self,
        status: Option<AbuseReportStatus>,
        cursor: Option<OperatorCursor>,
        limit: i64,
    ) -> Result<AbuseReportPage, DomainError> {
        let bounded = limit.clamp(1, 50);
        self.repo.list_abuse_reports(status, cursor, bounded).await
    }

    pub async fn resolve_abuse_report(
        &self,
        report_id: Uuid,
        operator_user_id: UserId,
        input: ResolveAbuseReportInput,
    ) -> Result<AbuseReport, DomainError> {
        let note = input.validate()?;
        self.repo
            .resolve_abuse_report(
                report_id,
                operator_user_id,
                input.status,
                &note,
                input.block_storefront,
                input.block_broadcasts,
            )
            .await
    }

    pub async fn moderate_master(
        &self,
        master_id: MasterId,
        operator_user_id: UserId,
        input: ModerateMasterInput,
    ) -> Result<ModeratedMasterSummary, DomainError> {
        let note = input.validate()?;
        self.repo
            .moderate_master(
                master_id,
                operator_user_id,
                input.is_blocked,
                input.is_broadcasts_blocked,
                &note,
            )
            .await
    }

    /// Транзакционное удаление и обезличивание ПДн по 152-ФЗ РФ (`<= 60 сек`).
    /// Внешние S3-URL записываются в долговечную outbox-очередь `jobs` (`purge_media`) в той же транзакции,
    /// после чего сразу запускается немедленный проход очистки (при сбое S3 воркер повторит с backoff).
    pub async fn anonymize_user_pdn(
        &self,
        target_user_id: UserId,
        actor_user_id: UserId,
        is_self_deletion: bool,
    ) -> Result<AnonymizeUserResult, DomainError> {
        let result = self
            .repo
            .anonymize_user_pdn_152fz(target_user_id, actor_user_id, is_self_deletion)
            .await?;
        if !result.media_urls_to_purge.is_empty() {
            let _ = self.process_purge_media_jobs_once(50).await;
        }
        Ok(result)
    }

    /// Выполняет один шаг фоновой очистки S3-медиа по 152-ФЗ (`FOR UPDATE SKIP LOCKED`, backoff).
    pub async fn process_purge_media_jobs_once(&self, limit: i64) -> Result<usize, DomainError> {
        let jobs = self.repo.claim_purge_media_jobs(limit.clamp(1, 50)).await?;
        let mut succeeded = 0usize;
        for job in jobs {
            match self.media_storage.delete_media_urls(&[job.url]).await {
                Ok(_) => {
                    self.repo.mark_purge_media_job_succeeded(job.job_id).await?;
                    succeeded += 1;
                }
                Err(err) => {
                    let _ = self
                        .repo
                        .mark_purge_media_job_failed(
                            job.job_id,
                            job.attempts,
                            job.max_attempts,
                            err.code(),
                        )
                        .await;
                }
            }
        }
        Ok(succeeded)
    }

    pub async fn get_jobs_health(&self) -> Result<JobsHealthSummary, DomainError> {
        self.repo.get_jobs_health().await
    }

    pub async fn list_audit_log(
        &self,
        cursor: Option<OperatorCursor>,
        limit: i64,
    ) -> Result<AuditLogPage, DomainError> {
        let bounded = limit.clamp(1, 100);
        self.repo.list_audit_log(cursor, bounded).await
    }

    pub async fn record_agent_api_call(
        &self,
        actor_user_id: UserId,
        api_token_id: Uuid,
        method: &str,
        path: &str,
        outcome: &str,
    ) -> Result<(), DomainError> {
        let action = format!("agent_api.{method} {path}");
        self.repo
            .append_audit_log(
                Some(actor_user_id),
                Some(api_token_id),
                &action,
                "api_route",
                None,
                outcome,
            )
            .await
    }

    pub async fn list_api_tokens(&self, user_id: UserId) -> Result<Vec<ApiTokenMeta>, DomainError> {
        self.repo.list_user_api_tokens(user_id).await
    }

    pub async fn create_api_token(
        &self,
        user_id: UserId,
        input: CreateApiTokenInput,
    ) -> Result<CreatedApiToken, DomainError> {
        let (name, scopes) = input.validate()?;
        let secret_part = self.crypto.generate_session_token();
        let raw_token = format!("mp_live_{secret_part}");
        let prefix: String = raw_token.chars().take(14).collect();
        let token_hash = self.crypto.hash_secret(&raw_token);

        let meta = self
            .repo
            .create_user_api_token(user_id, &name, &prefix, &token_hash, &scopes)
            .await?;

        Ok(CreatedApiToken { meta, raw_token })
    }

    pub async fn revoke_api_token(
        &self,
        user_id: UserId,
        token_id: Uuid,
    ) -> Result<(), DomainError> {
        let revoked = self.repo.revoke_user_api_token(user_id, token_id).await?;
        if !revoked {
            return Err(DomainError::Forbidden(
                "API-токен не найден или недоступен для вашего аккаунта".into(),
            ));
        }
        Ok(())
    }
}
