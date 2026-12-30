use master_platform_domain::showcase::{
    CatalogItem, ImageProcessorPort, MasterProfile, MediaBlob, MediaStoragePort, PublicStorefront,
    ShowcaseRepo, StoredMedia, UpsertCatalogItemInput, UpsertMasterProfileInput, RESERVED_SLUGS,
};
use master_platform_domain::{DomainError, MasterId, Slug, UserId};
use std::sync::Arc;
use uuid::Uuid;

const MAX_PHOTOS_PER_ITEM: usize = 10;
const MAX_UPLOAD_BYTES: usize = 10 * 1024 * 1024;

#[derive(Clone)]
pub struct ShowcaseService {
    repo: Arc<dyn ShowcaseRepo>,
    image_processor: Arc<dyn ImageProcessorPort>,
    media_storage: Arc<dyn MediaStoragePort>,
}

impl ShowcaseService {
    pub fn new(
        repo: Arc<dyn ShowcaseRepo>,
        image_processor: Arc<dyn ImageProcessorPort>,
        media_storage: Arc<dyn MediaStoragePort>,
    ) -> Self {
        Self {
            repo,
            image_processor,
            media_storage,
        }
    }

    pub async fn get_my_profile(
        &self,
        user_id: UserId,
    ) -> Result<Option<MasterProfile>, DomainError> {
        self.repo.find_master_by_user(user_id).await
    }

    pub async fn upsert_my_profile(
        &self,
        user_id: UserId,
        mut input: UpsertMasterProfileInput,
    ) -> Result<MasterProfile, DomainError> {
        if RESERVED_SLUGS.contains(&input.slug.as_str()) {
            return Err(DomainError::Validation(
                "Этот адрес витрины зарезервирован системой. Выберите другой".into(),
            ));
        }

        input.display_name = input.display_name.trim().to_string();
        if input.display_name.is_empty() || input.display_name.chars().count() > 80 {
            return Err(DomainError::Validation(
                "Название витрины должно содержать от 1 до 80 символов".into(),
            ));
        }
        input.specialty = input.specialty.trim().chars().take(120).collect();
        input.bio = input.bio.trim().chars().take(1000).collect();
        input.city = input.city.trim().chars().take(80).collect();
        input.payment_note = input.payment_note.trim().chars().take(400).collect();
        input.pickup_address = input.pickup_address.trim().chars().take(300).collect();
        input.pickup_schedule = input.pickup_schedule.trim().chars().take(200).collect();
        input.pickup_contact = input.pickup_contact.trim().chars().take(200).collect();

        input.avatar_url = validate_optional_url(input.avatar_url, "Аватар")?;
        input.payment_qr_url = validate_optional_url(input.payment_qr_url, "QR-код оплаты")?;
        input.payment_link = validate_optional_https_url(input.payment_link, "Платёжная ссылка")?;
        input.payment_sbp_phone = trim_opt(input.payment_sbp_phone, 32);
        input.payment_card_hint = trim_opt(input.payment_card_hint, 80);

        if !(0..=10_000).contains(&input.bonus_welcome_points) {
            return Err(DomainError::Validation(
                "Приветственные баллы должны быть в диапазоне от 0 до 10 000".into(),
            ));
        }
        if !(0..=30).contains(&input.bonus_percent) {
            return Err(DomainError::Validation(
                "Процент начисления бонусных баллов должен быть от 0 до 30 %".into(),
            ));
        }
        if !(0..=50).contains(&input.bonus_max_redeem_percent) {
            return Err(DomainError::Validation(
                "Максимальная доля оплаты баллами должна быть от 0 до 50 %".into(),
            ));
        }

        // Проверяем уникальность slug, чтобы вернуть понятную 409-ошибку до БД.
        if let Some(existing) = self.repo.find_master_by_slug(&input.slug).await? {
            if existing.user_id != user_id {
                return Err(DomainError::Conflict(
                    "Этот адрес витрины уже занят другим мастером".into(),
                ));
            }
        }

        self.repo.upsert_master(user_id, &input).await
    }

    pub async fn list_my_items(&self, master_id: MasterId) -> Result<Vec<CatalogItem>, DomainError> {
        self.repo.list_items_by_master(master_id, false).await
    }

    pub async fn create_item(
        &self,
        master_id: MasterId,
        input: UpsertCatalogItemInput,
    ) -> Result<CatalogItem, DomainError> {
        let normalized = validate_item_input(input)?;
        self.repo.create_item(master_id, &normalized).await
    }

    pub async fn update_item(
        &self,
        master_id: MasterId,
        item_id: Uuid,
        input: UpsertCatalogItemInput,
    ) -> Result<CatalogItem, DomainError> {
        ensure_item_belongs_to_master(&*self.repo, master_id, item_id).await?;
        let normalized = validate_item_input(input)?;
        self.repo.update_item(master_id, item_id, &normalized).await
    }

    pub async fn delete_item(&self, master_id: MasterId, item_id: Uuid) -> Result<(), DomainError> {
        ensure_item_belongs_to_master(&*self.repo, master_id, item_id).await?;
        self.repo.delete_item(master_id, item_id).await
    }

    pub async fn upload_media(
        &self,
        master_id: MasterId,
        raw_bytes: Vec<u8>,
    ) -> Result<StoredMedia, DomainError> {
        if raw_bytes.is_empty() {
            return Err(DomainError::Validation("Файл изображения пустой".into()));
        }
        if raw_bytes.len() > MAX_UPLOAD_BYTES {
            return Err(DomainError::Validation(
                "Размер исходного фото не должен превышать 10 МБ".into(),
            ));
        }
        let processed = self.image_processor.encode_webp_preview(raw_bytes).await?;
        self.media_storage.store_media(master_id, processed).await
    }

    pub async fn load_media(&self, media_id: Uuid) -> Result<Option<MediaBlob>, DomainError> {
        self.media_storage.load_media(media_id).await
    }

    pub async fn get_public_storefront(
        &self,
        slug: &Slug,
    ) -> Result<Option<PublicStorefront>, DomainError> {
        let Some(master) = self.repo.find_master_by_slug(slug).await? else {
            return Ok(None);
        };
        if !master.is_published || master.is_blocked {
            return Ok(None);
        }
        let items = self.repo.list_items_by_master(master.id, true).await?;
        Ok(Some(PublicStorefront { master, items }))
    }
}

async fn ensure_item_belongs_to_master(
    repo: &dyn ShowcaseRepo,
    master_id: MasterId,
    item_id: Uuid,
) -> Result<(), DomainError> {
    let Some(owner) = repo.find_item_owner(item_id).await? else {
        return Err(DomainError::NotFound("Позиция витрины не найдена".into()));
    };
    if owner != master_id {
        return Err(DomainError::Forbidden(
            "Нет доступа к позиции витрины другого мастера".into(),
        ));
    }
    Ok(())
}

fn validate_item_input(mut input: UpsertCatalogItemInput) -> Result<UpsertCatalogItemInput, DomainError> {
    input.title = input.title.trim().to_string();
    if input.title.is_empty() || input.title.chars().count() > 120 {
        return Err(DomainError::Validation(
            "Название позиции должно содержать от 1 до 120 символов".into(),
        ));
    }
    input.description = input.description.trim().chars().take(2000).collect();
    input.duration_label = input.duration_label.trim().chars().take(60).collect();

    let (clean_prepay_val, _) = input
        .prepay_mode
        .validate_and_compute(input.price_kopeks, input.prepay_value)?;
    input.prepay_value = clean_prepay_val;

    if input.photos.len() > MAX_PHOTOS_PER_ITEM {
        return Err(DomainError::Validation(
            "К одной позиции можно прикрепить не более 10 фотографий".into(),
        ));
    }
    let mut clean_photos = Vec::with_capacity(input.photos.len());
    for url in input.photos {
        let trimmed = url.trim();
        if trimmed.is_empty() {
            continue;
        }
        if !is_safe_media_url(trimmed) {
            return Err(DomainError::Validation(
                "Недопустимый адрес фотографии позиции".into(),
            ));
        }
        clean_photos.push(trimmed.to_string());
    }
    input.photos = clean_photos;
    Ok(input)
}

fn is_safe_media_url(url: &str) -> bool {
    url.len() <= 512 && (url.starts_with("/api/v1/media/") || url.starts_with("https://"))
}

fn validate_optional_url(raw: Option<String>, label: &str) -> Result<Option<String>, DomainError> {
    let Some(val) = raw.map(|s| s.trim().to_string()).filter(|s| !s.is_empty()) else {
        return Ok(None);
    };
    if !is_safe_media_url(&val) {
        return Err(DomainError::Validation(format!(
            "{label}: допускаются только загруженные файлы или https:// ссылки"
        )));
    }
    Ok(Some(val))
}

fn validate_optional_https_url(
    raw: Option<String>,
    label: &str,
) -> Result<Option<String>, DomainError> {
    let Some(val) = raw.map(|s| s.trim().to_string()).filter(|s| !s.is_empty()) else {
        return Ok(None);
    };
    if val.len() > 512 || !val.starts_with("https://") {
        return Err(DomainError::Validation(format!(
            "{label}: допускается только защищённая ссылка https://"
        )));
    }
    Ok(Some(val))
}

fn trim_opt(raw: Option<String>, max_chars: usize) -> Option<String> {
    raw.map(|s| s.trim().chars().take(max_chars).collect::<String>())
        .filter(|s| !s.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;
    use async_trait::async_trait;
    use chrono::Utc;
    use master_platform_domain::showcase::{ItemCategory, PrepayMode, ProcessedImage};
    use master_platform_domain::MoneyKopeks;
    use std::sync::Mutex;

    #[derive(Default)]
    struct MemShowcaseRepo {
        masters: Mutex<Vec<MasterProfile>>,
        items: Mutex<Vec<CatalogItem>>,
    }

    #[async_trait]
    impl ShowcaseRepo for MemShowcaseRepo {
        async fn find_master_by_user(
            &self,
            user_id: UserId,
        ) -> Result<Option<MasterProfile>, DomainError> {
            Ok(self
                .masters
                .lock()
                .unwrap()
                .iter()
                .find(|m| m.user_id == user_id)
                .cloned())
        }
        async fn find_master_by_slug(&self, slug: &Slug) -> Result<Option<MasterProfile>, DomainError> {
            Ok(self
                .masters
                .lock()
                .unwrap()
                .iter()
                .find(|m| &m.slug == slug)
                .cloned())
        }
        async fn upsert_master(
            &self,
            user_id: UserId,
            input: &UpsertMasterProfileInput,
        ) -> Result<MasterProfile, DomainError> {
            let mut guard = self.masters.lock().unwrap();
            let now = Utc::now();
            if let Some(m) = guard.iter_mut().find(|m| m.user_id == user_id) {
                m.slug = input.slug.clone();
                m.display_name = input.display_name.clone();
                m.updated_at = now;
                return Ok(m.clone());
            }
            let created = MasterProfile {
                id: MasterId(Uuid::now_v7()),
                user_id,
                slug: input.slug.clone(),
                display_name: input.display_name.clone(),
                specialty: input.specialty.clone(),
                bio: input.bio.clone(),
                city: input.city.clone(),
                avatar_url: input.avatar_url.clone(),
                is_indexed: input.is_indexed,
                is_published: input.is_published,
                is_blocked: false,
                payment_sbp_phone: input.payment_sbp_phone.clone(),
                payment_card_hint: input.payment_card_hint.clone(),
                payment_qr_url: input.payment_qr_url.clone(),
                payment_link: input.payment_link.clone(),
                payment_note: input.payment_note.clone(),
                kopek_hint_enabled: input.kopek_hint_enabled,
                pickup_enabled: input.pickup_enabled,
                pickup_address: input.pickup_address.clone(),
                pickup_schedule: input.pickup_schedule.clone(),
                pickup_contact: input.pickup_contact.clone(),
                delivery_cdek_enabled: input.delivery_cdek_enabled,
                delivery_post_enabled: input.delivery_post_enabled,
                bonus_enabled: input.bonus_enabled,
                bonus_welcome_points: input.bonus_welcome_points,
                bonus_percent: input.bonus_percent,
                bonus_max_redeem_percent: input.bonus_max_redeem_percent,
                require_client_email: input.require_client_email,
                created_at: now,
                updated_at: now,
            };
            guard.push(created.clone());
            Ok(created)
        }
        async fn list_items_by_master(
            &self,
            master_id: MasterId,
            only_active: bool,
        ) -> Result<Vec<CatalogItem>, DomainError> {
            Ok(self
                .items
                .lock()
                .unwrap()
                .iter()
                .filter(|i| i.master_id == master_id && (!only_active || i.is_active))
                .cloned()
                .collect())
        }
        async fn find_item_owner(&self, item_id: Uuid) -> Result<Option<MasterId>, DomainError> {
            Ok(self
                .items
                .lock()
                .unwrap()
                .iter()
                .find(|i| i.id == item_id)
                .map(|i| i.master_id))
        }
        async fn create_item(
            &self,
            master_id: MasterId,
            input: &UpsertCatalogItemInput,
        ) -> Result<CatalogItem, DomainError> {
            let now = Utc::now();
            let item = CatalogItem {
                id: Uuid::now_v7(),
                master_id,
                category: input.category,
                title: input.title.clone(),
                description: input.description.clone(),
                price_kopeks: input.price_kopeks,
                prepay_mode: input.prepay_mode,
                prepay_value: input.prepay_value,
                duration_label: input.duration_label.clone(),
                photos: input.photos.clone(),
                is_active: input.is_active,
                sort_order: input.sort_order,
                created_at: now,
                updated_at: now,
            };
            self.items.lock().unwrap().push(item.clone());
            Ok(item)
        }
        async fn update_item(
            &self,
            master_id: MasterId,
            item_id: Uuid,
            input: &UpsertCatalogItemInput,
        ) -> Result<CatalogItem, DomainError> {
            let mut guard = self.items.lock().unwrap();
            let item = guard
                .iter_mut()
                .find(|i| i.id == item_id && i.master_id == master_id)
                .ok_or_else(|| DomainError::NotFound("not found".into()))?;
            item.title = input.title.clone();
            Ok(item.clone())
        }
        async fn delete_item(&self, master_id: MasterId, item_id: Uuid) -> Result<(), DomainError> {
            self.items
                .lock()
                .unwrap()
                .retain(|i| !(i.id == item_id && i.master_id == master_id));
            Ok(())
        }
    }

    struct StubProcessor;
    #[async_trait]
    impl ImageProcessorPort for StubProcessor {
        async fn encode_webp_preview(&self, raw_bytes: Vec<u8>) -> Result<ProcessedImage, DomainError> {
            Ok(ProcessedImage {
                bytes: raw_bytes,
                content_type: "image/webp".into(),
            })
        }
    }

    struct StubStorage;
    #[async_trait]
    impl MediaStoragePort for StubStorage {
        async fn store_media(
            &self,
            _master_id: MasterId,
            image: ProcessedImage,
        ) -> Result<StoredMedia, DomainError> {
            let id = Uuid::now_v7();
            Ok(StoredMedia {
                id,
                url: format!("/api/v1/media/{id}"),
                content_type: image.content_type,
                size_bytes: image.bytes.len() as i32,
            })
        }
        async fn load_media(&self, _media_id: Uuid) -> Result<Option<MediaBlob>, DomainError> {
            Ok(None)
        }
        async fn delete_media_urls(&self, _urls: &[String]) -> Result<usize, DomainError> {
            Ok(0)
        }
    }

    #[tokio::test]
    async fn showcase_enforces_reserved_slug_and_tenant_isolation_403() {
        let svc = ShowcaseService::new(
            Arc::new(MemShowcaseRepo::default()),
            Arc::new(StubProcessor),
            Arc::new(StubStorage),
        );
        let u1 = UserId(Uuid::now_v7());
        let u2 = UserId(Uuid::now_v7());

        let base_input = |slug: &str| UpsertMasterProfileInput {
            slug: Slug::parse(slug).unwrap(),
            display_name: "Мастерская Анны".into(),
            specialty: "Авторская керамика".into(),
            bio: "".into(),
            city: "Москва".into(),
            avatar_url: None,
            is_indexed: true,
            is_published: true,
            payment_sbp_phone: None,
            payment_card_hint: None,
            payment_qr_url: None,
            payment_link: None,
            payment_note: "".into(),
            kopek_hint_enabled: false,
            pickup_enabled: true,
            pickup_address: "".into(),
            pickup_schedule: "".into(),
            pickup_contact: "".into(),
            delivery_cdek_enabled: true,
            delivery_post_enabled: true,
            bonus_enabled: true,
            bonus_welcome_points: 100,
            bonus_percent: 5,
            bonus_max_redeem_percent: 30,
            require_client_email: false,
        };

        assert!(matches!(
            svc.upsert_my_profile(u1, base_input("admin")).await,
            Err(DomainError::Validation(_))
        ));

        let m1 = svc.upsert_my_profile(u1, base_input("anna-ceramics")).await.unwrap();
        let m2 = svc.upsert_my_profile(u2, base_input("dmitry-craft")).await.unwrap();

        let item = svc
            .create_item(
                m1.id,
                UpsertCatalogItemInput {
                    category: ItemCategory::Ready,
                    title: "Кружка ручной лепки".into(),
                    description: "Каменная масса, обжиг 1220°C".into(),
                    price_kopeks: MoneyKopeks::new(280_000).unwrap(),
                    prepay_mode: PrepayMode::Percent,
                    prepay_value: 30,
                    duration_label: "В наличии".into(),
                    photos: vec![],
                    is_active: true,
                    sort_order: 0,
                },
            )
            .await
            .unwrap();

        // Чужой мастер (m2) получает 403 Forbidden при попытке редактировать или удалить позицию m1.
        let forbidden = svc.delete_item(m2.id, item.id).await.unwrap_err();
        assert!(matches!(forbidden, DomainError::Forbidden(_)));
    }
}
