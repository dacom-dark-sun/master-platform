pub mod social_buffer;

use async_trait::async_trait;
use chrono::Utc;
use hmac::{Hmac, Mac};
use image::codecs::jpeg::JpegEncoder;
use image::imageops::FilterType;
use image::{ImageFormat, ImageReader, Limits};
use master_platform_domain::showcase::{
    ImageProcessorPort, MediaBlob, MediaStoragePort, ProcessedImage, StoredMedia,
};
use master_platform_domain::{DomainError, MasterId};
use sha2::{Digest, Sha256};
use sqlx::{PgPool, Row};
use std::io::Cursor;
use std::time::Duration;
use uuid::Uuid;

const TARGET_MAX_BYTES: usize = 300 * 1024;
const MAX_DIMENSION: u32 = 1280;

type HmacSha256 = Hmac<Sha256>;

/// Нативная обработка изображений в `spawn_blocking` (NFR4: сжатие превью <= 300 КБ).
#[derive(Clone, Default)]
pub struct NativeImageProcessor;

#[async_trait]
impl ImageProcessorPort for NativeImageProcessor {
    async fn encode_webp_preview(&self, raw_bytes: Vec<u8>) -> Result<ProcessedImage, DomainError> {
        tokio::task::spawn_blocking(move || process_image_sync(&raw_bytes))
            .await
            .map_err(|_| DomainError::Internal("Ошибка потока обработки изображения".into()))?
    }
}

fn process_image_sync(raw_bytes: &[u8]) -> Result<ProcessedImage, DomainError> {
    let mut reader = ImageReader::new(Cursor::new(raw_bytes))
        .with_guessed_format()
        .map_err(|_| {
            DomainError::Validation(
                "Поддерживаются только изображения JPEG, PNG, WebP или GIF".into(),
            )
        })?;

    // Защита от decompression bomb / OOM: ограничиваем размеры и пиковую память декодирования до распаковки.
    let mut limits = Limits::default();
    limits.max_image_width = Some(8192);
    limits.max_image_height = Some(8192);
    limits.max_alloc = Some(64 * 1024 * 1024);
    reader.limits(limits);

    let img = reader.decode().map_err(|_| {
        DomainError::Validation(
            "Некорректное или слишком большое изображение (максимум 8192×8192 px)".into(),
        )
    })?;

    let resized = if img.width() > MAX_DIMENSION || img.height() > MAX_DIMENSION {
        img.resize(MAX_DIMENSION, MAX_DIMENSION, FilterType::Lanczos3)
    } else {
        img
    };

    // 1. Сначала пробуем нативный WebP.
    let mut webp_buf = Vec::new();
    if resized
        .write_to(&mut Cursor::new(&mut webp_buf), ImageFormat::WebP)
        .is_ok()
        && webp_buf.len() <= TARGET_MAX_BYTES
    {
        return Ok(ProcessedImage {
            bytes: webp_buf,
            content_type: "image/webp".into(),
        });
    }

    // 2. Если lossless WebP превышает 300 КБ, сжимаем адаптивным JPEG (<= 300 КБ).
    let rgb = resized.to_rgb8();
    for quality in [82u8, 72, 60, 48] {
        let mut jpg_buf = Vec::new();
        let mut enc = JpegEncoder::new_with_quality(&mut jpg_buf, quality);
        enc.encode_image(&rgb)
            .map_err(|_| DomainError::Internal("Не удалось сжать изображение".into()))?;
        if jpg_buf.len() <= TARGET_MAX_BYTES {
            return Ok(ProcessedImage {
                bytes: jpg_buf,
                content_type: "image/jpeg".into(),
            });
        }
    }

    // 3. Последний шаг для сверхдетальных кадров: уменьшаем до 900px/640px с жёсткой проверкой <= 300 КБ (NFR4).
    for (edge, quality) in [(900u32, 60u8), (640, 50), (480, 45)] {
        let smaller = resized.resize(edge, edge, FilterType::Triangle).to_rgb8();
        let mut jpg_buf = Vec::new();
        let mut enc = JpegEncoder::new_with_quality(&mut jpg_buf, quality);
        enc.encode_image(&smaller)
            .map_err(|_| DomainError::Internal("Не удалось сжать изображение".into()))?;
        if jpg_buf.len() <= TARGET_MAX_BYTES {
            return Ok(ProcessedImage {
                bytes: jpg_buf,
                content_type: "image/jpeg".into(),
            });
        }
    }

    Err(DomainError::Validation(
        "Изображение не удалось сжать до 300 КБ. Выберите другое фото".into(),
    ))
}

#[derive(Clone)]
pub struct S3Config {
    pub endpoint: String,
    pub bucket: String,
    pub access_key: String,
    pub secret_key: String,
    pub public_base_url: String,
}

/// Гибридное хранилище медиа: при настроенном S3 РФ грузит по SigV4 в бакет,
/// иначе сохраняет сжатый бинарник в PostgreSQL `media_assets` (для CI и стартового деплоя).
#[derive(Clone)]
pub struct HybridMediaStorage {
    pool: PgPool,
    s3: Option<S3Config>,
    http: reqwest::Client,
}

impl HybridMediaStorage {
    pub fn new(pool: PgPool, s3: Option<S3Config>) -> Self {
        let http = reqwest::Client::builder()
            .timeout(Duration::from_secs(15))
            .build()
            .expect("media reqwest client");
        Self { pool, s3, http }
    }

    async fn upload_to_s3(
        &self,
        cfg: &S3Config,
        key: &str,
        content_type: &str,
        body: &[u8],
    ) -> Result<String, DomainError> {
        let now = Utc::now();
        let amz_date = now.format("%Y%m%dT%H%M%SZ").to_string();
        let date_stamp = now.format("%Y%m%d").to_string();
        let region = "ru-central1";
        let service = "s3";

        let endpoint = cfg.endpoint.trim_end_matches('/');
        let host = endpoint
            .strip_prefix("https://")
            .or_else(|| endpoint.strip_prefix("http://"))
            .unwrap_or(endpoint)
            .split('/')
            .next()
            .unwrap_or(endpoint);

        let canonical_uri = format!("/{}/{}", cfg.bucket.trim_matches('/'), key);
        let payload_hash = hex::encode(Sha256::digest(body));

        let canonical_headers = format!(
            "content-type:{content_type}\nhost:{host}\nx-amz-content-sha256:{payload_hash}\nx-amz-date:{amz_date}\n"
        );
        let signed_headers = "content-type;host;x-amz-content-sha256;x-amz-date";
        let canonical_request = format!(
            "PUT\n{canonical_uri}\n\n{canonical_headers}\n{signed_headers}\n{payload_hash}"
        );
        let canonical_request_hash = hex::encode(Sha256::digest(canonical_request.as_bytes()));
        let credential_scope = format!("{date_stamp}/{region}/{service}/aws4_request");
        let string_to_sign = format!(
            "AWS4-HMAC-SHA256\n{amz_date}\n{credential_scope}\n{canonical_request_hash}"
        );

        let k_date = hmac_sha256(format!("AWS4{}", cfg.secret_key).as_bytes(), date_stamp.as_bytes());
        let k_region = hmac_sha256(&k_date, region.as_bytes());
        let k_service = hmac_sha256(&k_region, service.as_bytes());
        let k_signing = hmac_sha256(&k_service, b"aws4_request");
        let signature = hex::encode(hmac_sha256(&k_signing, string_to_sign.as_bytes()));

        let auth_header = format!(
            "AWS4-HMAC-SHA256 Credential={}/{}, SignedHeaders={}, Signature={}",
            cfg.access_key, credential_scope, signed_headers, signature
        );

        let url = format!("{endpoint}{canonical_uri}");
        let resp = self
            .http
            .put(&url)
            .header("content-type", content_type)
            .header("x-amz-content-sha256", &payload_hash)
            .header("x-amz-date", &amz_date)
            .header("authorization", auth_header)
            .body(body.to_vec())
            .send()
            .await
            .map_err(|_| {
                tracing::error!("s3 media upload network error");
                DomainError::ServiceUnavailable("Хранилище изображений временно недоступно".into())
            })?;

        if !resp.status().is_success() {
            tracing::error!(status = resp.status().as_u16(), "s3 media upload rejected");
            return Err(DomainError::ServiceUnavailable(
                "Не удалось сохранить изображение в S3".into(),
            ));
        }

        let public_base = cfg.public_base_url.trim_end_matches('/');
        Ok(format!("{public_base}/{key}"))
    }

    async fn delete_from_s3(&self, cfg: &S3Config, key: &str) -> Result<(), DomainError> {
        let now = Utc::now();
        let amz_date = now.format("%Y%m%dT%H%M%SZ").to_string();
        let date_stamp = now.format("%Y%m%d").to_string();
        let region = "ru-central1";
        let service = "s3";

        let endpoint = cfg.endpoint.trim_end_matches('/');
        let host = endpoint
            .strip_prefix("https://")
            .or_else(|| endpoint.strip_prefix("http://"))
            .unwrap_or(endpoint)
            .split('/')
            .next()
            .unwrap_or(endpoint);

        let clean_key = key.trim_start_matches('/');
        let canonical_uri = format!("/{}/{}", cfg.bucket.trim_matches('/'), clean_key);
        let empty_payload_hash = hex::encode(Sha256::digest(b""));

        let canonical_headers = format!(
            "host:{host}\nx-amz-content-sha256:{empty_payload_hash}\nx-amz-date:{amz_date}\n"
        );
        let signed_headers = "host;x-amz-content-sha256;x-amz-date";
        let canonical_request = format!(
            "DELETE\n{canonical_uri}\n\n{canonical_headers}\n{signed_headers}\n{empty_payload_hash}"
        );
        let canonical_request_hash = hex::encode(Sha256::digest(canonical_request.as_bytes()));
        let credential_scope = format!("{date_stamp}/{region}/{service}/aws4_request");
        let string_to_sign = format!(
            "AWS4-HMAC-SHA256\n{amz_date}\n{credential_scope}\n{canonical_request_hash}"
        );

        let k_date = hmac_sha256(format!("AWS4{}", cfg.secret_key).as_bytes(), date_stamp.as_bytes());
        let k_region = hmac_sha256(&k_date, region.as_bytes());
        let k_service = hmac_sha256(&k_region, service.as_bytes());
        let k_signing = hmac_sha256(&k_service, b"aws4_request");
        let signature = hex::encode(hmac_sha256(&k_signing, string_to_sign.as_bytes()));

        let auth_header = format!(
            "AWS4-HMAC-SHA256 Credential={}/{}, SignedHeaders={}, Signature={}",
            cfg.access_key, credential_scope, signed_headers, signature
        );

        let url = format!("{endpoint}{canonical_uri}");
        let resp = self
            .http
            .delete(&url)
            .header("x-amz-content-sha256", &empty_payload_hash)
            .header("x-amz-date", &amz_date)
            .header("authorization", auth_header)
            .send()
            .await
            .map_err(|_| {
                tracing::error!("s3 media delete network error");
                DomainError::ServiceUnavailable("Не удалось удалить медиафайл из S3".into())
            })?;

        let status = resp.status().as_u16();
        if resp.status().is_success() || status == 404 {
            return Ok(());
        }
        tracing::error!(status = status, "s3 media delete rejected");
        Err(DomainError::ServiceUnavailable(
            "Не удалось удалить медиафайл из S3".into(),
        ))
    }
}

fn hmac_sha256(key: &[u8], data: &[u8]) -> Vec<u8> {
    let mut mac = HmacSha256::new_from_slice(key).expect("HMAC key");
    mac.update(data);
    mac.finalize().into_bytes().to_vec()
}

#[async_trait]
impl MediaStoragePort for HybridMediaStorage {
    async fn store_media(
        &self,
        master_id: MasterId,
        image: ProcessedImage,
    ) -> Result<StoredMedia, DomainError> {
        let id = Uuid::now_v7();
        let size_bytes = image.bytes.len() as i32;
        let ext = if image.content_type == "image/webp" {
            "webp"
        } else {
            "jpg"
        };

        if let Some(cfg) = &self.s3 {
            let key = format!("masters/{}/{}.{}", master_id.0, id, ext);
            let url = self
                .upload_to_s3(cfg, &key, &image.content_type, &image.bytes)
                .await?;
            return Ok(StoredMedia {
                id,
                url,
                content_type: image.content_type,
                size_bytes,
            });
        }

        sqlx::query(
            "INSERT INTO media_assets (id, master_id, content_type, size_bytes, data)
             VALUES ($1, $2, $3, $4, $5)",
        )
        .bind(id)
        .bind(master_id.0)
        .bind(&image.content_type)
        .bind(size_bytes)
        .bind(&image.bytes)
        .execute(&self.pool)
        .await
        .map_err(|_| {
            tracing::error!("postgres media_assets insert error");
            DomainError::Internal("Не удалось сохранить изображение".into())
        })?;

        Ok(StoredMedia {
            id,
            url: format!("/api/v1/media/{id}"),
            content_type: image.content_type,
            size_bytes,
        })
    }

    async fn load_media(&self, media_id: Uuid) -> Result<Option<MediaBlob>, DomainError> {
        let row = sqlx::query("SELECT content_type, data FROM media_assets WHERE id = $1")
            .bind(media_id)
            .fetch_optional(&self.pool)
            .await
            .map_err(|_| DomainError::Internal("Ошибка загрузки изображения".into()))?;
        let Some(r) = row else {
            return Ok(None);
        };
        let content_type: String = r
            .try_get("content_type")
            .map_err(|_| DomainError::Internal("Ошибка чтения типа изображения".into()))?;
        let bytes: Vec<u8> = r
            .try_get("data")
            .map_err(|_| DomainError::Internal("Ошибка чтения данных изображения".into()))?;
        Ok(Some(MediaBlob {
            content_type,
            bytes,
        }))
    }

    async fn delete_media_urls(&self, urls: &[String]) -> Result<usize, DomainError> {
        let mut deleted = 0usize;
        let mut local_ids: Vec<Uuid> = Vec::new();
        let s3_prefix = self
            .s3
            .as_ref()
            .map(|c| format!("{}/", c.public_base_url.trim_end_matches('/')));

        for raw in urls {
            let trimmed = raw.trim();
            if let Some(suffix) = trimmed
                .strip_prefix("/api/v1/media/")
                .or_else(|| trimmed.split("/api/v1/media/").nth(1))
            {
                if let Some(id_str) = suffix.split(['?', '#', '/']).next() {
                    if let Ok(id) = Uuid::parse_str(id_str) {
                        local_ids.push(id);
                        continue;
                    }
                }
            }
            if let (Some(cfg), Some(prefix)) = (&self.s3, &s3_prefix) {
                if let Some(key) = trimmed.strip_prefix(prefix.as_str()) {
                    let clean_key = key.split(['?', '#']).next().unwrap_or("");
                    if clean_key.starts_with("masters/") && !clean_key.contains("..") {
                        self.delete_from_s3(cfg, clean_key).await?;
                        deleted += 1;
                    }
                }
            }
        }

        if !local_ids.is_empty() {
            let res = sqlx::query("DELETE FROM media_assets WHERE id = ANY($1)")
                .bind(&local_ids)
                .execute(&self.pool)
                .await
                .map_err(|_| DomainError::Internal("delete local media assets failed".into()))?;
            deleted += res.rows_affected() as usize;
        }

        Ok(deleted)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::{Rgba, RgbaImage};

    #[test]
    fn process_image_converts_png_to_compact_preview_under_300kb() {
        let mut img = RgbaImage::new(64, 64);
        for pixel in img.pixels_mut() {
            *pixel = Rgba([4, 120, 87, 255]);
        }
        let mut png_bytes = Vec::new();
        image::DynamicImage::ImageRgba8(img)
            .write_to(&mut Cursor::new(&mut png_bytes), ImageFormat::Png)
            .unwrap();

        let processed = process_image_sync(&png_bytes).unwrap();
        assert!(processed.bytes.len() <= TARGET_MAX_BYTES);
        assert!(
            processed.content_type == "image/webp" || processed.content_type == "image/jpeg"
        );
    }

    #[test]
    fn process_image_rejects_non_image_payload() {
        assert!(process_image_sync(b"<svg><script>alert(1)</script></svg>").is_err());
    }
}
