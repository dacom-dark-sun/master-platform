use crate::http::error::{ApiError, ApiErrorResponse};
use crate::http::extractors::{AuthUser, MasterScope};
use crate::http::AppState;
use axum::body::Body;
use axum::extract::{Multipart, Path, State};
use axum::http::{header, Response, StatusCode};
use axum::Json;
use chrono::{DateTime, Utc};
use master_platform_domain::showcase::{
    CatalogItem, ItemCategory, MasterProfile, PrepayMode, PublicStorefront,
    UpsertCatalogItemInput, UpsertMasterProfileInput,
};
use master_platform_domain::{DomainError, MoneyKopeks, Slug};
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use utoipa::ToSchema;
use uuid::Uuid;

#[derive(Debug, Serialize, ToSchema)]
pub struct MasterProfileDto {
    pub id: Uuid,
    pub slug: String,
    pub display_name: String,
    pub specialty: String,
    pub bio: String,
    pub city: String,
    pub avatar_url: Option<String>,
    pub is_indexed: bool,
    pub is_published: bool,
    pub payment_sbp_phone: Option<String>,
    pub payment_card_hint: Option<String>,
    pub payment_qr_url: Option<String>,
    pub payment_link: Option<String>,
    pub payment_note: String,
    pub kopek_hint_enabled: bool,
    pub pickup_enabled: bool,
    pub pickup_address: String,
    pub pickup_schedule: String,
    pub pickup_contact: String,
    pub delivery_cdek_enabled: bool,
    pub delivery_post_enabled: bool,
    pub bonus_enabled: bool,
    pub bonus_welcome_points: i32,
    pub bonus_percent: i32,
    pub bonus_max_redeem_percent: i32,
    pub require_client_email: bool,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

impl From<&MasterProfile> for MasterProfileDto {
    fn from(m: &MasterProfile) -> Self {
        Self {
            id: m.id.0,
            slug: m.slug.as_str().to_string(),
            display_name: m.display_name.clone(),
            specialty: m.specialty.clone(),
            bio: m.bio.clone(),
            city: m.city.clone(),
            avatar_url: m.avatar_url.clone(),
            is_indexed: m.is_indexed,
            is_published: m.is_published,
            payment_sbp_phone: m.payment_sbp_phone.clone(),
            payment_card_hint: m.payment_card_hint.clone(),
            payment_qr_url: m.payment_qr_url.clone(),
            payment_link: m.payment_link.clone(),
            payment_note: m.payment_note.clone(),
            kopek_hint_enabled: m.kopek_hint_enabled,
            pickup_enabled: m.pickup_enabled,
            pickup_address: m.pickup_address.clone(),
            pickup_schedule: m.pickup_schedule.clone(),
            pickup_contact: m.pickup_contact.clone(),
            delivery_cdek_enabled: m.delivery_cdek_enabled,
            delivery_post_enabled: m.delivery_post_enabled,
            bonus_enabled: m.bonus_enabled,
            bonus_welcome_points: m.bonus_welcome_points,
            bonus_percent: m.bonus_percent,
            bonus_max_redeem_percent: m.bonus_max_redeem_percent,
            require_client_email: m.require_client_email,
            created_at: m.created_at,
            updated_at: m.updated_at,
        }
    }
}

#[derive(Debug, Serialize, ToSchema)]
pub struct MasterProfileEnvelope {
    pub profile: Option<MasterProfileDto>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct UpsertMasterProfileRequest {
    pub slug: String,
    pub display_name: String,
    #[serde(default)]
    pub specialty: String,
    #[serde(default)]
    pub bio: String,
    #[serde(default)]
    pub city: String,
    #[serde(default)]
    pub avatar_url: Option<String>,
    #[serde(default = "default_true")]
    pub is_indexed: bool,
    #[serde(default = "default_true")]
    pub is_published: bool,
    #[serde(default)]
    pub payment_sbp_phone: Option<String>,
    #[serde(default)]
    pub payment_card_hint: Option<String>,
    #[serde(default)]
    pub payment_qr_url: Option<String>,
    #[serde(default)]
    pub payment_link: Option<String>,
    #[serde(default)]
    pub payment_note: String,
    #[serde(default)]
    pub kopek_hint_enabled: bool,
    #[serde(default = "default_true")]
    pub pickup_enabled: bool,
    #[serde(default)]
    pub pickup_address: String,
    #[serde(default)]
    pub pickup_schedule: String,
    #[serde(default)]
    pub pickup_contact: String,
    #[serde(default = "default_true")]
    pub delivery_cdek_enabled: bool,
    #[serde(default = "default_true")]
    pub delivery_post_enabled: bool,
    #[serde(default = "default_true")]
    pub bonus_enabled: bool,
    #[serde(default = "default_welcome_points")]
    pub bonus_welcome_points: i32,
    #[serde(default = "default_bonus_percent")]
    pub bonus_percent: i32,
    #[serde(default = "default_max_redeem")]
    pub bonus_max_redeem_percent: i32,
    #[serde(default)]
    pub require_client_email: bool,
}

fn default_true() -> bool {
    true
}
fn default_welcome_points() -> i32 {
    100
}
fn default_bonus_percent() -> i32 {
    5
}
fn default_max_redeem() -> i32 {
    30
}

#[derive(Debug, Serialize, ToSchema)]
pub struct CatalogItemDto {
    pub id: Uuid,
    pub master_id: Uuid,
    pub category: String,
    pub title: String,
    pub description: String,
    pub price_kopeks: i64,
    pub prepay_mode: String,
    pub prepay_value: i64,
    pub duration_label: String,
    pub photos: Vec<String>,
    pub is_active: bool,
    pub sort_order: i32,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

impl From<&CatalogItem> for CatalogItemDto {
    fn from(i: &CatalogItem) -> Self {
        Self {
            id: i.id,
            master_id: i.master_id.0,
            category: i.category.as_str().to_string(),
            title: i.title.clone(),
            description: i.description.clone(),
            price_kopeks: i.price_kopeks.as_i64(),
            prepay_mode: i.prepay_mode.as_str().to_string(),
            prepay_value: i.prepay_value,
            duration_label: i.duration_label.clone(),
            photos: i.photos.clone(),
            is_active: i.is_active,
            sort_order: i.sort_order,
            created_at: i.created_at,
            updated_at: i.updated_at,
        }
    }
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct UpsertCatalogItemRequest {
    pub category: String,
    pub title: String,
    #[serde(default)]
    pub description: String,
    pub price_kopeks: i64,
    #[serde(default = "default_prepay_mode")]
    pub prepay_mode: String,
    #[serde(default)]
    pub prepay_value: i64,
    #[serde(default)]
    pub duration_label: String,
    #[serde(default)]
    pub photos: Vec<String>,
    #[serde(default = "default_true")]
    pub is_active: bool,
    #[serde(default)]
    pub sort_order: i32,
}

fn default_prepay_mode() -> String {
    "none".to_string()
}

#[derive(Debug, Serialize, ToSchema)]
pub struct UploadedMediaDto {
    pub id: Uuid,
    pub url: String,
    pub content_type: String,
    pub size_bytes: i32,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct PublicMasterDto {
    pub id: Uuid,
    pub slug: String,
    pub display_name: String,
    pub specialty: String,
    pub bio: String,
    pub city: String,
    pub avatar_url: Option<String>,
    pub is_indexed: bool,
    pub payment_sbp_phone: Option<String>,
    pub payment_card_hint: Option<String>,
    pub payment_qr_url: Option<String>,
    pub payment_link: Option<String>,
    pub payment_note: String,
    pub kopek_hint_enabled: bool,
    pub pickup_enabled: bool,
    pub pickup_address: String,
    pub pickup_schedule: String,
    pub pickup_contact: String,
    pub delivery_cdek_enabled: bool,
    pub delivery_post_enabled: bool,
    pub bonus_enabled: bool,
    pub bonus_welcome_points: i32,
    pub bonus_percent: i32,
    pub bonus_max_redeem_percent: i32,
    pub require_client_email: bool,
}

impl From<&MasterProfile> for PublicMasterDto {
    fn from(m: &MasterProfile) -> Self {
        Self {
            id: m.id.0,
            slug: m.slug.as_str().to_string(),
            display_name: m.display_name.clone(),
            specialty: m.specialty.clone(),
            bio: m.bio.clone(),
            city: m.city.clone(),
            avatar_url: m.avatar_url.clone(),
            is_indexed: m.is_indexed,
            payment_sbp_phone: m.payment_sbp_phone.clone(),
            payment_card_hint: m.payment_card_hint.clone(),
            payment_qr_url: m.payment_qr_url.clone(),
            payment_link: m.payment_link.clone(),
            payment_note: m.payment_note.clone(),
            kopek_hint_enabled: m.kopek_hint_enabled,
            pickup_enabled: m.pickup_enabled,
            pickup_address: m.pickup_address.clone(),
            pickup_schedule: m.pickup_schedule.clone(),
            pickup_contact: m.pickup_contact.clone(),
            delivery_cdek_enabled: m.delivery_cdek_enabled,
            delivery_post_enabled: m.delivery_post_enabled,
            bonus_enabled: m.bonus_enabled,
            bonus_welcome_points: m.bonus_welcome_points,
            bonus_percent: m.bonus_percent,
            bonus_max_redeem_percent: m.bonus_max_redeem_percent,
            require_client_email: m.require_client_email,
        }
    }
}

#[derive(Debug, Serialize, ToSchema)]
pub struct PublicStorefrontDto {
    pub master: PublicMasterDto,
    pub items: Vec<CatalogItemDto>,
}

impl From<&PublicStorefront> for PublicStorefrontDto {
    fn from(s: &PublicStorefront) -> Self {
        Self {
            master: PublicMasterDto::from(&s.master),
            items: s.items.iter().map(CatalogItemDto::from).collect(),
        }
    }
}

fn require_showcase(
    state: &AppState,
) -> Result<&Arc<master_platform_application::showcase::ShowcaseService>, ApiError> {
    state.showcase.as_ref().ok_or_else(|| {
        ApiError(DomainError::ServiceUnavailable(
            "Модуль витрины недоступен без базы данных".into(),
        ))
    })
}

fn parse_item_input(req: UpsertCatalogItemRequest) -> Result<UpsertCatalogItemInput, ApiError> {
    Ok(UpsertCatalogItemInput {
        category: ItemCategory::parse(&req.category)?,
        title: req.title,
        description: req.description,
        price_kopeks: MoneyKopeks::new(req.price_kopeks)?,
        prepay_mode: PrepayMode::parse(&req.prepay_mode)?,
        prepay_value: req.prepay_value,
        duration_label: req.duration_label,
        photos: req.photos,
        is_active: req.is_active,
        sort_order: req.sort_order,
    })
}

#[utoipa::path(
    get,
    path = "/api/v1/master/profile",
    tag = "showcase",
    responses(
        (status = 200, description = "Профиль витрины мастера (или null до первичной настройки)", body = MasterProfileEnvelope),
        (status = 401, description = "Требуется авторизация", body = ApiErrorResponse)
    )
)]
pub async fn get_my_master_profile(
    State(state): State<AppState>,
    auth: AuthUser,
) -> Result<Json<MasterProfileEnvelope>, ApiError> {
    auth.require_scope("showcase:read")?;
    let svc = require_showcase(&state)?;
    let profile = svc.get_my_profile(auth.0.user.id).await?;
    Ok(Json(MasterProfileEnvelope {
        profile: profile.as_ref().map(MasterProfileDto::from),
    }))
}

#[utoipa::path(
    put,
    path = "/api/v1/master/profile",
    tag = "showcase",
    request_body = UpsertMasterProfileRequest,
    responses(
        (status = 200, description = "Профиль и настройки витрины сохранены", body = MasterProfileDto),
        (status = 401, description = "Требуется авторизация", body = ApiErrorResponse),
        (status = 409, description = "Адрес витрины уже занят", body = ApiErrorResponse),
        (status = 422, description = "Ошибка валидации настроек", body = ApiErrorResponse)
    )
)]
pub async fn upsert_my_master_profile(
    State(state): State<AppState>,
    auth: AuthUser,
    Json(req): Json<UpsertMasterProfileRequest>,
) -> Result<Json<MasterProfileDto>, ApiError> {
    auth.require_scope("showcase:write")?;
    let svc = require_showcase(&state)?;
    let input = UpsertMasterProfileInput {
        slug: Slug::parse(&req.slug)?,
        display_name: req.display_name,
        specialty: req.specialty,
        bio: req.bio,
        city: req.city,
        avatar_url: req.avatar_url,
        is_indexed: req.is_indexed,
        is_published: req.is_published,
        payment_sbp_phone: req.payment_sbp_phone,
        payment_card_hint: req.payment_card_hint,
        payment_qr_url: req.payment_qr_url,
        payment_link: req.payment_link,
        payment_note: req.payment_note,
        kopek_hint_enabled: req.kopek_hint_enabled,
        pickup_enabled: req.pickup_enabled,
        pickup_address: req.pickup_address,
        pickup_schedule: req.pickup_schedule,
        pickup_contact: req.pickup_contact,
        delivery_cdek_enabled: req.delivery_cdek_enabled,
        delivery_post_enabled: req.delivery_post_enabled,
        bonus_enabled: req.bonus_enabled,
        bonus_welcome_points: req.bonus_welcome_points,
        bonus_percent: req.bonus_percent,
        bonus_max_redeem_percent: req.bonus_max_redeem_percent,
        require_client_email: req.require_client_email,
    };
    let saved = svc.upsert_my_profile(auth.0.user.id, input).await?;
    Ok(Json(MasterProfileDto::from(&saved)))
}

#[utoipa::path(
    get,
    path = "/api/v1/master/catalog-items",
    tag = "showcase",
    responses(
        (status = 200, description = "Список всех позиций витрины текущего мастера", body = Vec<CatalogItemDto>),
        (status = 403, description = "Профиль мастера не создан", body = ApiErrorResponse)
    )
)]
pub async fn list_my_catalog_items(
    State(state): State<AppState>,
    scope: MasterScope,
) -> Result<Json<Vec<CatalogItemDto>>, ApiError> {
    scope.require_scope("showcase:read")?;
    let svc = require_showcase(&state)?;
    let items = svc.list_my_items(scope.master_id).await?;
    Ok(Json(items.iter().map(CatalogItemDto::from).collect()))
}

#[utoipa::path(
    post,
    path = "/api/v1/master/catalog-items",
    tag = "showcase",
    request_body = UpsertCatalogItemRequest,
    responses(
        (status = 201, description = "Позиция витрины создана", body = CatalogItemDto),
        (status = 403, description = "Профиль мастера не создан", body = ApiErrorResponse),
        (status = 422, description = "Ошибка валидации позиции", body = ApiErrorResponse)
    )
)]
pub async fn create_catalog_item(
    State(state): State<AppState>,
    scope: MasterScope,
    Json(req): Json<UpsertCatalogItemRequest>,
) -> Result<(StatusCode, Json<CatalogItemDto>), ApiError> {
    scope.require_scope("showcase:write")?;
    let svc = require_showcase(&state)?;
    let input = parse_item_input(req)?;
    let item = svc.create_item(scope.master_id, input).await?;
    Ok((StatusCode::CREATED, Json(CatalogItemDto::from(&item))))
}

#[utoipa::path(
    put,
    path = "/api/v1/master/catalog-items/{id}",
    tag = "showcase",
    params(
        ("id" = Uuid, Path, description = "Идентификатор позиции витрины")
    ),
    request_body = UpsertCatalogItemRequest,
    responses(
        (status = 200, description = "Позиция витрины обновлена", body = CatalogItemDto),
        (status = 403, description = "Попытка изменить чужую позицию", body = ApiErrorResponse),
        (status = 404, description = "Позиция не найдена", body = ApiErrorResponse)
    )
)]
pub async fn update_catalog_item(
    State(state): State<AppState>,
    scope: MasterScope,
    Path(id): Path<Uuid>,
    Json(req): Json<UpsertCatalogItemRequest>,
) -> Result<Json<CatalogItemDto>, ApiError> {
    scope.require_scope("showcase:write")?;
    let svc = require_showcase(&state)?;
    let input = parse_item_input(req)?;
    let item = svc.update_item(scope.master_id, id, input).await?;
    Ok(Json(CatalogItemDto::from(&item)))
}

#[utoipa::path(
    delete,
    path = "/api/v1/master/catalog-items/{id}",
    tag = "showcase",
    params(
        ("id" = Uuid, Path, description = "Идентификатор позиции витрины")
    ),
    responses(
        (status = 204, description = "Позиция витрины удалена"),
        (status = 403, description = "Попытка удалить чужую позицию", body = ApiErrorResponse),
        (status = 404, description = "Позиция не найдена", body = ApiErrorResponse)
    )
)]
pub async fn delete_catalog_item(
    State(state): State<AppState>,
    scope: MasterScope,
    Path(id): Path<Uuid>,
) -> Result<StatusCode, ApiError> {
    scope.require_scope("showcase:write")?;
    let svc = require_showcase(&state)?;
    svc.delete_item(scope.master_id, id).await?;
    Ok(StatusCode::NO_CONTENT)
}

#[utoipa::path(
    post,
    path = "/api/v1/master/media",
    tag = "showcase",
    responses(
        (status = 201, description = "Изображение сжато (<= 300 КБ) и сохранено", body = UploadedMediaDto),
        (status = 403, description = "Профиль мастера не создан", body = ApiErrorResponse),
        (status = 422, description = "Неподдерживаемый формат файла", body = ApiErrorResponse)
    )
)]
pub async fn upload_master_media(
    State(state): State<AppState>,
    scope: MasterScope,
    mut multipart: Multipart,
) -> Result<(StatusCode, Json<UploadedMediaDto>), ApiError> {
    scope.require_scope("showcase:write")?;
    let svc = require_showcase(&state)?;

    while let Some(field) = multipart
        .next_field()
        .await
        .map_err(|_| ApiError(DomainError::Validation("Некорректные данные загрузки файла".into())))?
    {
        if field.name() == Some("file") || field.file_name().is_some() {
            let bytes = field
                .bytes()
                .await
                .map_err(|_| ApiError(DomainError::Validation("Не удалось прочитать файл".into())))?;
            let stored = svc.upload_media(scope.master_id, bytes.to_vec()).await?;
            return Ok((
                StatusCode::CREATED,
                Json(UploadedMediaDto {
                    id: stored.id,
                    url: stored.url,
                    content_type: stored.content_type,
                    size_bytes: stored.size_bytes,
                }),
            ));
        }
    }

    Err(ApiError(DomainError::Validation(
        "Прикрепите файл изображения в поле file".into(),
    )))
}

#[utoipa::path(
    get,
    path = "/api/v1/media/{id}",
    tag = "showcase",
    params(
        ("id" = Uuid, Path, description = "Идентификатор загруженного медиафайла")
    ),
    responses(
        (status = 200, description = "Сжатое изображение WebP/JPEG"),
        (status = 404, description = "Файл не найден", body = ApiErrorResponse)
    )
)]
pub async fn get_media_asset(
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
) -> Result<Response<Body>, ApiError> {
    let svc = require_showcase(&state)?;
    let Some(blob) = svc.load_media(id).await? else {
        return Err(ApiError(DomainError::NotFound(
            "Изображение не найдено".into(),
        )));
    };
    Ok(Response::builder()
        .status(StatusCode::OK)
        .header(header::CONTENT_TYPE, blob.content_type)
        .header(header::CACHE_CONTROL, "public, max-age=31536000, immutable")
        .header(header::X_CONTENT_TYPE_OPTIONS, "nosniff")
        .body(Body::from(blob.bytes))
        .unwrap())
}

#[utoipa::path(
    get,
    path = "/api/v1/public/masters/{slug}",
    tag = "public",
    params(
        ("slug" = String, Path, description = "Короткий адрес витрины мастера (без @)")
    ),
    responses(
        (status = 200, description = "Публичная витрина мастера и активные позиции", body = PublicStorefrontDto),
        (status = 404, description = "Витрина не найдена или скрыта", body = ApiErrorResponse)
    )
)]
pub async fn get_public_storefront(
    State(state): State<AppState>,
    Path(slug_raw): Path<String>,
) -> Result<Json<PublicStorefrontDto>, ApiError> {
    let svc = require_showcase(&state)?;
    let slug = Slug::parse(&slug_raw)?;
    let Some(storefront) = svc.get_public_storefront(&slug).await? else {
        return Err(ApiError(DomainError::NotFound(
            "Витрина мастера не найдена".into(),
        )));
    };
    Ok(Json(PublicStorefrontDto::from(&storefront)))
}
