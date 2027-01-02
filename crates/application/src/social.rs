//! Срез social (E10): мультиканальные анонсы, контент-календарь до 14 дней,
//! временный S3-буфер с немедленной очисткой и кросспостинг в Telegram / ВК / Instagram.

use chrono::{Duration, Utc};
use master_platform_domain::messaging::CreateAnnouncementInput;
use master_platform_domain::social::{
    validate_media_dimensions, ConnectSocialAccountInput, CreateSocialPostInput,
    PresignSocialMediaInput, PresignedSocialUpload, SocialAccount, SocialMediaAsset,
    SocialMediaKind, SocialMediaStoragePort, SocialPlatform, SocialPost, SocialPostCursor,
    SocialPostPage, SocialPostStatus, SocialPublishOutcome, SocialPublisherPort, SocialRepoPort,
    SocialTargetStatus, TokenCipherPort, UpdateSocialPostInput, MAX_SCHEDULE_HORIZON_DAYS,
    MAX_SOCIAL_IMAGE_BYTES, MAX_SOCIAL_VIDEO_BYTES, SOCIAL_MEDIA_TTL_DAYS,
};
use master_platform_domain::{DomainError, MasterId};
use std::sync::Arc;
use uuid::Uuid;

use crate::messaging::MessagingService;

#[derive(Debug, Default, Clone)]
pub struct SocialWorkerTick {
    pub claimed: usize,
    pub published: usize,
    pub pending_container: usize,
    pub retried: usize,
    pub failed: usize,
    pub purged_media: usize,
    pub refreshed_tokens: usize,
}

pub struct SocialService {
    repo: Arc<dyn SocialRepoPort>,
    storage: Arc<dyn SocialMediaStoragePort>,
    publisher: Arc<dyn SocialPublisherPort>,
    cipher: Arc<dyn TokenCipherPort>,
    messaging: Arc<MessagingService>,
}

impl SocialService {
    pub fn new(
        repo: Arc<dyn SocialRepoPort>,
        storage: Arc<dyn SocialMediaStoragePort>,
        publisher: Arc<dyn SocialPublisherPort>,
        cipher: Arc<dyn TokenCipherPort>,
        messaging: Arc<MessagingService>,
    ) -> Self {
        Self {
            repo,
            storage,
            publisher,
            cipher,
            messaging,
        }
    }

    pub fn is_external_s3_configured(&self) -> bool {
        self.storage.is_external_s3_configured()
    }

    pub fn instagram_oauth_start_url(&self, state: &str, redirect_uri: &str) -> Option<String> {
        self.publisher.instagram_oauth_start_url(state, redirect_uri)
    }

    pub async fn complete_instagram_oauth(
        &self,
        master_id: MasterId,
        code: &str,
        redirect_uri: &str,
    ) -> Result<SocialAccount, DomainError> {
        let ig = self
            .publisher
            .exchange_instagram_oauth_code(code, redirect_uri)
            .await
            .map_err(DomainError::ServiceUnavailable)?;
        self.connect_account(
            master_id,
            ConnectSocialAccountInput {
                platform: SocialPlatform::Instagram,
                display_name: ig.display_name,
                external_id: ig.ig_user_id,
                access_token_plain: ig.long_lived_token,
                refresh_token_plain: None,
                secondary_token_plain: None,
                token_expires_at: Some(ig.expires_at),
            },
        )
        .await
    }

    pub async fn list_accounts(&self, master_id: MasterId) -> Result<Vec<SocialAccount>, DomainError> {
        self.repo.list_accounts(master_id).await
    }

    pub async fn connect_account(
        &self,
        master_id: MasterId,
        input: ConnectSocialAccountInput,
    ) -> Result<SocialAccount, DomainError> {
        let (display_name, external_id) = input.validate()?;
        let access_enc = if input.access_token_plain.trim().is_empty() {
            String::new()
        } else {
            self.cipher.encrypt(input.access_token_plain.trim())?
        };
        let refresh_enc = match input.refresh_token_plain.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
            Some(plain) => Some(self.cipher.encrypt(plain)?),
            None => None,
        };
        let secondary_enc = match input.secondary_token_plain.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
            Some(plain) => Some(self.cipher.encrypt(plain)?),
            None => None,
        };

        self.repo
            .upsert_account(
                master_id,
                input.platform,
                &display_name,
                &external_id,
                &access_enc,
                refresh_enc.as_deref(),
                secondary_enc.as_deref(),
                input.token_expires_at,
            )
            .await
    }

    pub async fn delete_account(
        &self,
        master_id: MasterId,
        account_id: Uuid,
    ) -> Result<(), DomainError> {
        let deleted = self.repo.delete_account(master_id, account_id).await?;
        if !deleted {
            return Err(DomainError::Forbidden(
                "Канал соцсети не найден или принадлежит другой мастерской".into(),
            ));
        }
        Ok(())
    }

    pub async fn presign_media(
        &self,
        master_id: MasterId,
        input: PresignSocialMediaInput,
    ) -> Result<PresignedSocialUpload, DomainError> {
        let (media_kind, ext) = input.validate()?;
        let asset_id = Uuid::now_v7();
        let s3_key = format!("tmp-posts/{}/{}.{}", master_id.0, asset_id, ext);
        let mime = input.mime_type.trim().to_ascii_lowercase();
        let (public_url, upload_url, direct_s3) =
            self.storage.prepare_presigned_upload(asset_id, &s3_key, &mime)?;

        let now = Utc::now();
        let asset = SocialMediaAsset {
            id: asset_id,
            master_id,
            s3_key,
            public_url,
            mime_type: mime,
            media_kind,
            size_bytes: input.size_bytes,
            width: input.width,
            height: input.height,
            duration_sec: input.duration_sec,
            is_uploaded: false,
            expires_at: now + Duration::days(SOCIAL_MEDIA_TTL_DAYS),
            deleted_at: None,
            created_at: now,
        };
        let saved = self.repo.create_media_asset(&asset).await?;
        Ok(PresignedSocialUpload {
            asset: saved,
            upload_url,
            upload_method: "PUT".to_string(),
            direct_s3,
        })
    }

    pub async fn upload_fallback_media(
        &self,
        master_id: MasterId,
        asset_id: Uuid,
        bytes: Vec<u8>,
        width: Option<i32>,
        height: Option<i32>,
        duration_sec: Option<i32>,
    ) -> Result<SocialMediaAsset, DomainError> {
        let Some(asset) = self.repo.get_media_asset_for_master(master_id, asset_id).await? else {
            return Err(DomainError::Forbidden(
                "Медиафайл не найден или принадлежит другой мастерской".into(),
            ));
        };
        if asset.is_uploaded {
            return Err(DomainError::Conflict(
                "Медиафайл уже загружен и не подлежит перезаписи".into(),
            ));
        }
        validate_media_dimensions(width, height, duration_sec)?;
        let max_bytes = match asset.media_kind {
            SocialMediaKind::Image => MAX_SOCIAL_IMAGE_BYTES,
            SocialMediaKind::Video => MAX_SOCIAL_VIDEO_BYTES,
        };
        if bytes.is_empty() || (bytes.len() as i64) > max_bytes {
            return Err(DomainError::Validation(format!(
                "Размер загруженного файла вне допустимого диапазона (до {} МБ)",
                max_bytes / (1024 * 1024)
            )));
        }
        let actual_len = bytes.len() as i64;
        let public_url = self
            .storage
            .store_fallback_bytes(asset.id, &asset.s3_key, &asset.mime_type, bytes)
            .await?;
        self.repo
            .confirm_media_asset(
                master_id,
                asset_id,
                Some(&public_url),
                Some(actual_len),
                width,
                height,
                duration_sec,
            )
            .await
    }

    /// Возвращает временную ссылку предпросмотра для самого мастера (307 Redirect на Presigned GET в R2
    /// или локальный /api/v1/media/{id} при работе без внешнего R2).
    pub async fn resolve_master_preview_url(
        &self,
        master_id: MasterId,
        asset_id: Uuid,
    ) -> Result<String, DomainError> {
        let Some(asset) = self.repo.get_media_asset_for_master(master_id, asset_id).await? else {
            return Err(DomainError::Forbidden(
                "Медиафайл не найден или принадлежит другой мастерской".into(),
            ));
        };
        if !asset.is_uploaded {
            return Err(DomainError::NotFound(
                "Медиафайл ещё не завершил загрузку".into(),
            ));
        }
        if asset.deleted_at.is_some() {
            return Err(DomainError::NotFound(
                "Временный медиафайл уже удалён после публикации".into(),
            ));
        }
        Ok(self
            .storage
            .resolve_delivery_url(&asset.s3_key, &asset.public_url, 900))
    }

    pub async fn confirm_media(
        &self,
        master_id: MasterId,
        asset_id: Uuid,
        width: Option<i32>,
        height: Option<i32>,
        duration_sec: Option<i32>,
    ) -> Result<SocialMediaAsset, DomainError> {
        validate_media_dimensions(width, height, duration_sec)?;
        let Some(asset) = self
            .repo
            .get_media_asset_for_master(master_id, asset_id)
            .await?
        else {
            return Err(DomainError::Forbidden(
                "Медиафайл не найден или принадлежит другой мастерской".into(),
            ));
        };
        let max_bytes = match asset.media_kind {
            SocialMediaKind::Image => MAX_SOCIAL_IMAGE_BYTES,
            SocialMediaKind::Video => MAX_SOCIAL_VIDEO_BYTES,
        };
        let verified_size = self
            .storage
            .verify_uploaded_object(&asset.s3_key, max_bytes)
            .await?;
        self.repo
            .confirm_media_asset(
                master_id,
                asset_id,
                None,
                verified_size,
                width,
                height,
                duration_sec,
            )
            .await
    }

    pub async fn create_post(
        &self,
        master_id: MasterId,
        input: CreateSocialPostInput,
    ) -> Result<SocialPost, DomainError> {
        let (title, body, norm_key) = input.validate(Utc::now())?;
        self.repo
            .create_post(master_id, &input, &title, &body, norm_key.as_deref())
            .await
    }

    pub async fn list_posts(
        &self,
        master_id: MasterId,
        from: Option<chrono::DateTime<Utc>>,
        to: Option<chrono::DateTime<Utc>>,
        cursor: Option<SocialPostCursor>,
        limit: i64,
    ) -> Result<SocialPostPage, DomainError> {
        self.repo
            .list_posts(master_id, from, to, cursor, limit.clamp(1, 50))
            .await
    }

    pub async fn update_post(
        &self,
        master_id: MasterId,
        post_id: Uuid,
        input: UpdateSocialPostInput,
    ) -> Result<SocialPost, DomainError> {
        if let Some(Some(sched)) = input.scheduled_at {
            let now = Utc::now();
            if sched > now + Duration::days(MAX_SCHEDULE_HORIZON_DAYS) {
                return Err(DomainError::Validation(format!(
                    "Планирование публикации доступно не более чем на {MAX_SCHEDULE_HORIZON_DAYS} дней вперёд"
                )));
            }
            if sched < now - Duration::minutes(5) {
                return Err(DomainError::Validation(
                    "Дата публикации не может быть в прошлом".into(),
                ));
            }
        }
        self.repo.update_post(master_id, post_id, &input).await
    }

    pub async fn cancel_post(
        &self,
        master_id: MasterId,
        post_id: Uuid,
    ) -> Result<SocialPost, DomainError> {
        // Очистка S3-буфера поставлена в durable outbox (purge_social_media) внутри транзакции cancel_post
        // и исполняется фоновым воркером без блокировки HTTP-запроса и без захвата задач других тенантов.
        self.repo.cancel_post(master_id, post_id).await
    }

    pub async fn duplicate_post(
        &self,
        master_id: MasterId,
        post_id: Uuid,
        as_draft: bool,
        created_by_agent: bool,
    ) -> Result<SocialPost, DomainError> {
        let Some(orig) = self.repo.get_post_for_master(master_id, post_id).await? else {
            return Err(DomainError::Forbidden(
                "Публикация не найдена или принадлежит другой мастерской".into(),
            ));
        };
        if created_by_agent && !as_draft && orig.publish_to_clients {
            return Err(DomainError::Forbidden(
                "Рассылку клиентам платформы ИИ-агент может дублировать только черновиком (as_draft=true) на подтверждение мастера".into(),
            ));
        }
        let active_media_ids: Vec<Uuid> = orig
            .media
            .iter()
            .filter(|m| m.deleted_at.is_none() && m.is_uploaded && m.expires_at > Utc::now())
            .map(|m| m.id)
            .collect();
        let targets = orig
            .targets
            .iter()
            .map(|t| master_platform_domain::social::SocialPostTargetInput {
                social_account_id: t.social_account_id,
                post_kind: t.post_kind,
                caption_override: t.caption_override.clone(),
                story_link_url: t.story_link_url.clone(),
            })
            .collect();
        let dup_input = CreateSocialPostInput {
            title: orig.title,
            body: orig.body,
            save_as_draft: as_draft,
            scheduled_at: None,
            publish_to_clients: orig.publish_to_clients,
            client_target_qr_id: orig.client_target_qr_id,
            media_ids: active_media_ids,
            targets,
            created_by_agent,
            idempotency_key: None,
        };
        self.create_post(master_id, dup_input).await
    }

    pub async fn retry_failed_targets(
        &self,
        master_id: MasterId,
        post_id: Uuid,
    ) -> Result<SocialPost, DomainError> {
        self.repo.retry_failed_targets(master_id, post_id).await
    }

    async fn process_purge_media_jobs(&self, limit: i64) -> Result<usize, DomainError> {
        let jobs = self.repo.claim_purge_media_jobs(limit.clamp(1, 50)).await?;
        let mut purged = 0usize;
        for job in jobs {
            match self
                .storage
                .delete_buffer_object(&job.s3_key, &job.public_url)
                .await
            {
                Ok(()) => {
                    if self
                        .repo
                        .mark_purge_media_done(job.job_id, job.asset_id)
                        .await
                        .is_ok()
                    {
                        purged += 1;
                    }
                }
                Err(_) => {
                    let _ = self
                        .repo
                        .mark_purge_media_failed(
                            job.job_id,
                            job.attempts,
                            job.max_attempts,
                            "S3_PURGE_ERROR",
                        )
                        .await;
                }
            }
        }
        Ok(purged)
    }

    /// Один шаг фонового воркера E10: публикация запланированных постов, опрос IG-контейнеров,
    /// немедленная очистка S3-буфера и автообновление истекающих токенов соцсетей.
    pub async fn process_social_jobs_once(
        &self,
        batch_limit: i64,
    ) -> Result<SocialWorkerTick, DomainError> {
        let jobs = self.repo.claim_social_jobs(batch_limit.clamp(1, 30)).await?;
        let mut tick = SocialWorkerTick {
            claimed: jobs.len(),
            ..Default::default()
        };

        for job in jobs {
            let Some(post) = self.repo.load_post_internal(job.post_id).await? else {
                let _ = self
                    .repo
                    .mark_social_job_discarded(job.job_id, "POST_NOT_FOUND")
                    .await;
                continue;
            };
            if post.master_id != job.master_id {
                let _ = self
                    .repo
                    .mark_social_job_discarded(job.job_id, "MASTER_MISMATCH")
                    .await;
                continue;
            }
            if post.status == SocialPostStatus::Cancelled {
                let _ = self
                    .repo
                    .mark_social_job_discarded(job.job_id, "POST_CANCELLED")
                    .await;
                continue;
            }

            // Ветка 1: рассылка клиентам платформы (создаёт запись в announcements E07 с 152-ФЗ).
            if job.target_id.is_none() {
                if post.client_announcement_id.is_some() {
                    let _ = self
                        .repo
                        .mark_social_job_discarded(job.job_id, "CLIENT_BROADCAST_ALREADY_DONE")
                        .await;
                    continue;
                }
                let ann_res = self
                    .messaging
                    .create_announcement(
                        job.master_id,
                        CreateAnnouncementInput {
                            title: post.title.clone(),
                            body: post.body.clone(),
                            target_qr_id: post.client_target_qr_id,
                            idempotency_key: Some(format!("social-post-{}", post.id)),
                        },
                    )
                    .await;
                match ann_res {
                    Ok(batch) => {
                        self.repo
                            .mark_client_broadcast_done(job.job_id, post.id, batch.announcement.id)
                            .await?;
                        tick.published += 1;
                    }
                    Err(_) => {
                        let retried = self
                            .repo
                            .mark_client_broadcast_failed(
                                job.job_id,
                                post.id,
                                job.attempts,
                                job.max_attempts,
                                "CLIENT_BROADCAST_ERROR",
                            )
                            .await?;
                        if retried {
                            tick.retried += 1;
                        } else {
                            tick.failed += 1;
                        }
                    }
                }
                continue;
            }

            let target_id = job.target_id.expect("checked above");
            let Some(target) = post.targets.iter().find(|t| t.id == target_id) else {
                let _ = self
                    .repo
                    .mark_social_job_discarded(job.job_id, "TARGET_NOT_FOUND")
                    .await;
                continue;
            };
            if matches!(
                target.status,
                SocialTargetStatus::Cancelled | SocialTargetStatus::Published
            ) {
                let _ = self
                    .repo
                    .mark_social_job_discarded(job.job_id, "TARGET_ALREADY_TERMINAL")
                    .await;
                continue;
            }
            let Some(secrets) = self
                .repo
                .load_account_secrets(job.master_id, target.social_account_id)
                .await?
            else {
                let retried = self
                    .repo
                    .mark_target_failed(
                        job.job_id,
                        post.id,
                        target_id,
                        job.attempts,
                        job.max_attempts,
                        "Канал соцсети удалён или отключён",
                    )
                    .await?;
                if retried {
                    tick.retried += 1;
                } else {
                    tick.failed += 1;
                }
                continue;
            };

            let access_plain = if secrets.access_token_enc.is_empty() {
                String::new()
            } else {
                match self.cipher.decrypt(&secrets.access_token_enc) {
                    Ok(v) => v,
                    Err(_) => {
                        let retried = self
                            .repo
                            .mark_target_failed(
                                job.job_id,
                                post.id,
                                target_id,
                                job.attempts,
                                job.max_attempts,
                                "Ошибка расшифровки ключа канала — переподключите соцсеть",
                            )
                            .await?;
                        if retried {
                            tick.retried += 1;
                        } else {
                            tick.failed += 1;
                        }
                        continue;
                    }
                }
            };
            let secondary_plain = match secrets.secondary_token_enc.as_deref() {
                Some(enc) if !enc.is_empty() => self.cipher.decrypt(enc).ok(),
                _ => None,
            };

            let outcome = if job.job_type == "poll_ig_container" {
                let container_id = target.external_container_id.as_deref().unwrap_or("");
                self.publisher
                    .poll_instagram_container(&secrets, &access_plain, container_id)
                    .await
            } else {
                // Для каждого активного медиа подставляем свежий 1-часовой HTTPS-URL (публичный или Presigned GET R2).
                let mut post_for_delivery = post.clone();
                for m in &mut post_for_delivery.media {
                    if m.deleted_at.is_none() {
                        m.public_url = self.storage.resolve_delivery_url(
                            &m.s3_key,
                            &m.public_url,
                            3600,
                        );
                    }
                }
                self.publisher
                    .publish_target(
                        &post_for_delivery,
                        target,
                        &secrets,
                        &access_plain,
                        secondary_plain.as_deref(),
                    )
                    .await
            };

            match outcome {
                Ok(SocialPublishOutcome::Published {
                    external_post_id,
                    external_url,
                }) => {
                    self.repo
                        .mark_target_published(
                            job.job_id,
                            post.id,
                            target_id,
                            &external_post_id,
                            external_url.as_deref(),
                        )
                        .await?;
                    tick.published += 1;
                }
                Ok(SocialPublishOutcome::PendingContainer {
                    container_id,
                    poll_after_secs,
                }) => {
                    self.repo
                        .mark_target_container_pending(
                            job.job_id,
                            target_id,
                            &container_id,
                            poll_after_secs,
                        )
                        .await?;
                    tick.pending_container += 1;
                }
                Err(err_msg) => {
                    let retried = self
                        .repo
                        .mark_target_failed(
                            job.job_id,
                            post.id,
                            target_id,
                            job.attempts,
                            job.max_attempts,
                            &err_msg,
                        )
                        .await?;
                    if retried {
                        tick.retried += 1;
                    } else {
                        tick.failed += 1;
                    }
                }
            }
        }

        // 1) Ставим в durable outbox протухшие (TTL > 15 дней) и сиротские файлы.
        // 2) Исполняем все готовые outbox-задачи purge_social_media (как немедленные после публикации, так и TTL).
        let _ = self
            .repo
            .enqueue_expired_social_media_purges(Utc::now(), 20)
            .await?;
        tick.purged_media += self.process_purge_media_jobs(30).await?;

        // Фоновое автообновление истекающих токенов (VK ID 1 ч, Instagram 60 дн) с FOR UPDATE SKIP LOCKED и backoff >= 10 мин.
        let expiring = self
            .repo
            .list_expiring_accounts(Utc::now() + Duration::minutes(15), 10)
            .await?;
        for acc in expiring {
            let access_plain = if acc.access_token_enc.is_empty() {
                String::new()
            } else {
                self.cipher.decrypt(&acc.access_token_enc).unwrap_or_default()
            };
            let refresh_plain = acc
                .refresh_token_enc
                .as_deref()
                .and_then(|e| self.cipher.decrypt(e).ok());
            let secondary_plain = acc
                .secondary_token_enc
                .as_deref()
                .and_then(|e| self.cipher.decrypt(e).ok());

            if let Ok(Some((new_tok, new_ref, new_exp))) = self
                .publisher
                .refresh_account_token(
                    &acc,
                    &access_plain,
                    refresh_plain.as_deref(),
                    secondary_plain.as_deref(),
                )
                .await
            {
                if let Ok(enc_tok) = self.cipher.encrypt(&new_tok) {
                    let enc_ref = new_ref.as_deref().and_then(|r| self.cipher.encrypt(r).ok());
                    // Для VK обновляем secondary_token (VK ID), для Instagram — access_token.
                    let (acc_enc, sec_enc) = match acc.account.platform {
                        master_platform_domain::social::SocialPlatform::VkGroup => {
                            (None, Some(enc_tok.as_str()))
                        }
                        _ => (Some(enc_tok.as_str()), None),
                    };
                    if self
                        .repo
                        .update_account_tokens(
                            acc.account.id,
                            acc_enc,
                            enc_ref.as_deref(),
                            sec_enc,
                            new_exp,
                        )
                        .await
                        .is_ok()
                    {
                        tick.refreshed_tokens += 1;
                    }
                }
            }
        }

        Ok(tick)
    }
}
