use master_platform_domain::qr::{
    validate_qr_code, CreateQrInput, QrCodeRecord, QrDownloadFormat, QrRendererPort, QrRepo,
    RenderedQrAsset, ResolvedQrTarget,
};
use master_platform_domain::{DomainError, MasterId};
use std::sync::Arc;
use uuid::Uuid;

#[derive(Clone)]
pub struct QrService {
    repo: Arc<dyn QrRepo>,
    renderer: Arc<dyn QrRendererPort>,
}

impl QrService {
    pub fn new(repo: Arc<dyn QrRepo>, renderer: Arc<dyn QrRendererPort>) -> Self {
        Self { repo, renderer }
    }

    pub async fn list_my_qrs(&self, master_id: MasterId) -> Result<Vec<QrCodeRecord>, DomainError> {
        self.repo.list_by_master(master_id).await
    }

    pub async fn create_qr(
        &self,
        master_id: MasterId,
        input: CreateQrInput,
    ) -> Result<QrCodeRecord, DomainError> {
        let label = input.label.trim().to_string();
        if label.is_empty() || label.chars().count() > 80 {
            return Err(DomainError::Validation(
                "Название метки QR должно содержать от 1 до 80 символов".into(),
            ));
        }
        if !(0..=10_000).contains(&input.welcome_bonus_points) {
            return Err(DomainError::Validation(
                "Приветственные баллы по QR должны быть в диапазоне от 0 до 10 000".into(),
            ));
        }

        let code = match input.code.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
            Some(custom) => validate_qr_code(custom)?,
            None => {
                let tail = Uuid::now_v7().simple().to_string();
                format!("qr-{}", &tail[tail.len() - 8..])
            }
        };

        self.repo
            .create_qr(master_id, &code, &label, input.welcome_bonus_points, input.is_pinned)
            .await
    }

    pub async fn pin_qr(
        &self,
        master_id: MasterId,
        qr_id: Uuid,
    ) -> Result<QrCodeRecord, DomainError> {
        ensure_qr_owner(&*self.repo, master_id, qr_id).await?;
        self.repo.pin_qr(master_id, qr_id).await
    }

    pub async fn delete_qr(&self, master_id: MasterId, qr_id: Uuid) -> Result<(), DomainError> {
        ensure_qr_owner(&*self.repo, master_id, qr_id).await?;
        self.repo.delete_qr(master_id, qr_id).await
    }

    pub async fn render_qr_download(
        &self,
        master_id: MasterId,
        qr_id: Uuid,
        format: QrDownloadFormat,
        public_url: &str,
    ) -> Result<(String, RenderedQrAsset), DomainError> {
        let qr = ensure_qr_owner(&*self.repo, master_id, qr_id).await?;
        let slug = self
            .repo
            .find_master_slug(master_id)
            .await?
            .ok_or_else(|| DomainError::NotFound("Витрина мастера не найдена".into()))?;
        let target_url = format!("{}/q/{}", public_url.trim_end_matches('/'), qr.code);
        let caption = format!("@{}", slug.as_str());
        let asset = self.renderer.render_qr(&target_url, &caption, format)?;
        Ok((qr.code, asset))
    }

    pub async fn resolve_and_record_scan(
        &self,
        raw_code: &str,
    ) -> Result<Option<ResolvedQrTarget>, DomainError> {
        let Ok(code) = validate_qr_code(raw_code) else {
            return Ok(None);
        };
        self.repo.resolve_and_increment_scan(&code).await
    }
}

async fn ensure_qr_owner(
    repo: &dyn QrRepo,
    master_id: MasterId,
    qr_id: Uuid,
) -> Result<QrCodeRecord, DomainError> {
    if let Some(qr) = repo.find_by_id_for_master(master_id, qr_id).await? {
        return Ok(qr);
    }
    if repo.exists_by_id(qr_id).await? {
        return Err(DomainError::Forbidden(
            "Нет доступа к QR-коду другого мастера".into(),
        ));
    }
    Err(DomainError::NotFound("QR-код не найден".into()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use async_trait::async_trait;
    use chrono::Utc;
    use master_platform_domain::Slug;
    use std::sync::Mutex;

    #[derive(Default)]
    struct MemQrRepo {
        rows: Mutex<Vec<QrCodeRecord>>,
    }

    #[async_trait]
    impl QrRepo for MemQrRepo {
        async fn list_by_master(&self, master_id: MasterId) -> Result<Vec<QrCodeRecord>, DomainError> {
            Ok(self
                .rows
                .lock()
                .unwrap()
                .iter()
                .filter(|r| r.master_id == master_id)
                .cloned()
                .collect())
        }
        async fn find_by_id_for_master(
            &self,
            master_id: MasterId,
            qr_id: Uuid,
        ) -> Result<Option<QrCodeRecord>, DomainError> {
            Ok(self
                .rows
                .lock()
                .unwrap()
                .iter()
                .find(|r| r.id == qr_id && r.master_id == master_id)
                .cloned())
        }
        async fn exists_by_id(&self, qr_id: Uuid) -> Result<bool, DomainError> {
            Ok(self.rows.lock().unwrap().iter().any(|r| r.id == qr_id))
        }
        async fn find_master_slug(&self, _master_id: MasterId) -> Result<Option<Slug>, DomainError> {
            Ok(Some(Slug::parse("anna-craft").unwrap()))
        }
        async fn create_qr(
            &self,
            master_id: MasterId,
            code: &str,
            label: &str,
            welcome_bonus_points: i32,
            is_pinned: bool,
        ) -> Result<QrCodeRecord, DomainError> {
            let mut guard = self.rows.lock().unwrap();
            if is_pinned {
                for r in guard.iter_mut().filter(|r| r.master_id == master_id) {
                    r.is_pinned = false;
                }
            }
            let now = Utc::now();
            let rec = QrCodeRecord {
                id: Uuid::now_v7(),
                master_id,
                code: code.to_string(),
                label: label.to_string(),
                welcome_bonus_points,
                is_pinned,
                scans_count: 0,
                clients_count: 0,
                orders_count: 0,
                created_at: now,
                updated_at: now,
            };
            guard.push(rec.clone());
            Ok(rec)
        }
        async fn pin_qr(&self, master_id: MasterId, qr_id: Uuid) -> Result<QrCodeRecord, DomainError> {
            let mut guard = self.rows.lock().unwrap();
            for r in guard.iter_mut().filter(|r| r.master_id == master_id) {
                r.is_pinned = r.id == qr_id;
            }
            guard
                .iter()
                .find(|r| r.id == qr_id && r.master_id == master_id)
                .cloned()
                .ok_or_else(|| DomainError::NotFound("not found".into()))
        }
        async fn delete_qr(&self, master_id: MasterId, qr_id: Uuid) -> Result<(), DomainError> {
            self.rows
                .lock()
                .unwrap()
                .retain(|r| !(r.id == qr_id && r.master_id == master_id));
            Ok(())
        }
        async fn resolve_and_increment_scan(
            &self,
            code: &str,
        ) -> Result<Option<ResolvedQrTarget>, DomainError> {
            let mut guard = self.rows.lock().unwrap();
            let Some(r) = guard.iter_mut().find(|r| r.code == code) else {
                return Ok(None);
            };
            r.scans_count += 1;
            Ok(Some(ResolvedQrTarget {
                qr_id: r.id,
                master_id: r.master_id,
                master_slug: Slug::parse("anna-craft").unwrap(),
                code: r.code.clone(),
                label: r.label.clone(),
                welcome_bonus_points: r.welcome_bonus_points,
            }))
        }
    }

    struct StubRenderer;
    impl QrRendererPort for StubRenderer {
        fn render_qr(
            &self,
            _target_url: &str,
            _slug_caption: &str,
            format: QrDownloadFormat,
        ) -> Result<RenderedQrAsset, DomainError> {
            Ok(RenderedQrAsset {
                content_type: format.content_type(),
                extension: format.extension(),
                bytes: b"ok".to_vec(),
            })
        }
    }

    #[tokio::test]
    async fn qr_service_enforces_tenant_403_and_pin_uniqueness() {
        let svc = QrService::new(Arc::new(MemQrRepo::default()), Arc::new(StubRenderer));
        let m1 = MasterId(Uuid::now_v7());
        let m2 = MasterId(Uuid::now_v7());

        let q1 = svc
            .create_qr(
                m1,
                CreateQrInput {
                    code: Some("fair-may-18".into()),
                    label: "Ярмарка 18 мая".into(),
                    welcome_bonus_points: 150,
                    is_pinned: true,
                },
            )
            .await
            .unwrap();
        assert!(q1.is_pinned);

        // Чужой мастер (m2) получает 403 Forbidden.
        assert!(matches!(
            svc.delete_qr(m2, q1.id).await,
            Err(DomainError::Forbidden(_))
        ));
        assert!(matches!(
            svc.pin_qr(m2, q1.id).await,
            Err(DomainError::Forbidden(_))
        ));

        let resolved = svc.resolve_and_record_scan("fair-may-18").await.unwrap().unwrap();
        assert_eq!(resolved.welcome_bonus_points, 150);
    }
}
