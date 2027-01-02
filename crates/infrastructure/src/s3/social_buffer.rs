use async_trait::async_trait;
use chrono::Utc;
use hmac::{Hmac, Mac};
use master_platform_domain::social::SocialMediaStoragePort;
use master_platform_domain::DomainError;
use sha2::{Digest, Sha256};
use sqlx::PgPool;
use std::time::Duration;
use uuid::Uuid;

type HmacSha256 = Hmac<Sha256>;

/// Конфигурация внешнего S3-буфера для кросспостинга (Cloudflare R2 или другой зарубежный S3).
#[derive(Clone)]
pub struct SocialS3Config {
    pub endpoint: String,
    pub bucket: String,
    pub region: String,
    pub access_key: String,
    pub secret_key: String,
    /// Опциональный публичный базовый URL (например, `https://pub-xxx.r2.dev`).
    /// Если не задан, бакет остаётся полностью приватным, а для доставки и предпросмотра
    /// генерируются временные SigV4 Presigned GET URL.
    pub public_base_url: Option<String>,
}

/// Временный буфер медиа для кросспостинга:
/// - при заданном `SOCIAL_S3_*` выдаёт AWS SigV4 Presigned PUT URL для прямой загрузки браузером
///   и удаляет объект по SigV4 DELETE сразу после доставки во все площадки;
/// - в CI/dev без внешнего S3 хранит файл в `media_assets` PostgreSQL и также удаляет сразу после публикации.
#[derive(Clone)]
pub struct SocialBufferStorage {
    pool: PgPool,
    s3: Option<SocialS3Config>,
    public_app_url: String,
    http: reqwest::Client,
}

impl SocialBufferStorage {
    pub fn new(pool: PgPool, s3: Option<SocialS3Config>, public_app_url: String) -> Self {
        let http = reqwest::Client::builder()
            .timeout(Duration::from_secs(20))
            .build()
            .expect("social buffer reqwest client");
        Self {
            pool,
            s3,
            public_app_url: public_app_url.trim_end_matches('/').to_string(),
            http,
        }
    }

    fn hmac_sha256(key: &[u8], data: &[u8]) -> Vec<u8> {
        let mut mac = HmacSha256::new_from_slice(key).expect("HMAC accepts any key");
        mac.update(data);
        mac.finalize().into_bytes().to_vec()
    }

    fn percent_encode_uri_segment(raw: &str) -> String {
        let mut out = String::with_capacity(raw.len());
        for b in raw.bytes() {
            match b {
                b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                    out.push(b as char)
                }
                _ => out.push_str(&format!("%{b:02X}")),
            }
        }
        out
    }

    fn percent_encode_path(path: &str) -> String {
        path.split('/')
            .map(Self::percent_encode_uri_segment)
            .collect::<Vec<_>>()
            .join("/")
    }

    /// Строит AWS Signature V4 Presigned URL (`PUT` или `GET`, совместим с Cloudflare R2, MinIO и AWS S3).
    pub fn build_presigned_url(
        cfg: &SocialS3Config,
        method: &str,
        key: &str,
        expires_secs: u64,
    ) -> String {
        let now = Utc::now();
        let amz_date = now.format("%Y%m%dT%H%M%SZ").to_string();
        let date_stamp = now.format("%Y%m%d").to_string();
        let region = if cfg.region.trim().is_empty() {
            "auto"
        } else {
            cfg.region.trim()
        };
        let service = "s3";

        let endpoint = cfg.endpoint.trim_end_matches('/');
        let host = endpoint
            .strip_prefix("https://")
            .or_else(|| endpoint.strip_prefix("http://"))
            .unwrap_or(endpoint)
            .split('/')
            .next()
            .unwrap_or(endpoint);

        let canonical_uri = format!(
            "/{}/{}",
            Self::percent_encode_uri_segment(cfg.bucket.trim_matches('/')),
            Self::percent_encode_path(key.trim_start_matches('/'))
        );

        let credential_scope = format!("{date_stamp}/{region}/{service}/aws4_request");
        let credential = format!("{}/{credential_scope}", cfg.access_key);

        let mut query_pairs = vec![
            ("X-Amz-Algorithm", "AWS4-HMAC-SHA256".to_string()),
            ("X-Amz-Credential", Self::percent_encode_uri_segment(&credential)),
            ("X-Amz-Date", amz_date.clone()),
            ("X-Amz-Expires", expires_secs.to_string()),
            ("X-Amz-SignedHeaders", "host".to_string()),
        ];
        query_pairs.sort_by(|a, b| a.0.cmp(b.0));
        let canonical_query = query_pairs
            .iter()
            .map(|(k, v)| format!("{k}={v}"))
            .collect::<Vec<_>>()
            .join("&");

        let canonical_headers = format!("host:{host}\n");
        let canonical_request = format!(
            "{method}\n{canonical_uri}\n{canonical_query}\n{canonical_headers}\nhost\nUNSIGNED-PAYLOAD"
        );
        let canonical_hash = hex::encode(Sha256::digest(canonical_request.as_bytes()));
        let string_to_sign = format!(
            "AWS4-HMAC-SHA256\n{amz_date}\n{credential_scope}\n{canonical_hash}"
        );

        let k_date = Self::hmac_sha256(format!("AWS4{}", cfg.secret_key).as_bytes(), date_stamp.as_bytes());
        let k_region = Self::hmac_sha256(&k_date, region.as_bytes());
        let k_service = Self::hmac_sha256(&k_region, service.as_bytes());
        let k_signing = Self::hmac_sha256(&k_service, b"aws4_request");
        let signature = hex::encode(Self::hmac_sha256(&k_signing, string_to_sign.as_bytes()));

        format!("{endpoint}{canonical_uri}?{canonical_query}&X-Amz-Signature={signature}")
    }

    pub fn build_presigned_put_url(
        cfg: &SocialS3Config,
        key: &str,
        expires_secs: u64,
    ) -> String {
        Self::build_presigned_url(cfg, "PUT", key, expires_secs)
    }

    pub fn build_presigned_get_url(
        cfg: &SocialS3Config,
        key: &str,
        expires_secs: u64,
    ) -> String {
        Self::build_presigned_url(cfg, "GET", key, expires_secs)
    }

    async fn put_s3_object(
        &self,
        cfg: &SocialS3Config,
        key: &str,
        mime_type: &str,
        bytes: Vec<u8>,
    ) -> Result<(), DomainError> {
        let now = Utc::now();
        let amz_date = now.format("%Y%m%dT%H%M%SZ").to_string();
        let date_stamp = now.format("%Y%m%d").to_string();
        let region = if cfg.region.trim().is_empty() {
            "auto"
        } else {
            cfg.region.trim()
        };
        let service = "s3";

        let endpoint = cfg.endpoint.trim_end_matches('/');
        let host = endpoint
            .strip_prefix("https://")
            .or_else(|| endpoint.strip_prefix("http://"))
            .unwrap_or(endpoint)
            .split('/')
            .next()
            .unwrap_or(endpoint);

        let canonical_uri = format!(
            "/{}/{}",
            Self::percent_encode_uri_segment(cfg.bucket.trim_matches('/')),
            Self::percent_encode_path(key.trim_start_matches('/'))
        );
        let payload_hash = hex::encode(Sha256::digest(&bytes));
        let canonical_headers = format!(
            "content-type:{mime_type}\nhost:{host}\nx-amz-content-sha256:{payload_hash}\nx-amz-date:{amz_date}\n"
        );
        let signed_headers = "content-type;host;x-amz-content-sha256;x-amz-date";
        let canonical_request = format!(
            "PUT\n{canonical_uri}\n\n{canonical_headers}\n{signed_headers}\n{payload_hash}"
        );
        let canonical_hash = hex::encode(Sha256::digest(canonical_request.as_bytes()));
        let credential_scope = format!("{date_stamp}/{region}/{service}/aws4_request");
        let string_to_sign = format!(
            "AWS4-HMAC-SHA256\n{amz_date}\n{credential_scope}\n{canonical_hash}"
        );

        let k_date = Self::hmac_sha256(format!("AWS4{}", cfg.secret_key).as_bytes(), date_stamp.as_bytes());
        let k_region = Self::hmac_sha256(&k_date, region.as_bytes());
        let k_service = Self::hmac_sha256(&k_region, service.as_bytes());
        let k_signing = Self::hmac_sha256(&k_service, b"aws4_request");
        let signature = hex::encode(Self::hmac_sha256(&k_signing, string_to_sign.as_bytes()));

        let authorization = format!(
            "AWS4-HMAC-SHA256 Credential={}/{}, SignedHeaders={}, Signature={}",
            cfg.access_key, credential_scope, signed_headers, signature
        );

        let url = format!("{endpoint}{canonical_uri}");
        let resp = self
            .http
            .put(&url)
            .header("Content-Type", mime_type)
            .header("x-amz-content-sha256", &payload_hash)
            .header("x-amz-date", &amz_date)
            .header("Authorization", authorization)
            .body(bytes)
            .send()
            .await
            .map_err(|_| DomainError::ServiceUnavailable("Ошибка загрузки файла в облачное хранилище".into()))?;

        if !resp.status().is_success() {
            return Err(DomainError::ServiceUnavailable(
                "Облачное хранилище отклонило загрузку файла".into(),
            ));
        }
        Ok(())
    }

    async fn delete_s3_object(&self, cfg: &SocialS3Config, key: &str) -> Result<(), DomainError> {
        let now = Utc::now();
        let amz_date = now.format("%Y%m%dT%H%M%SZ").to_string();
        let date_stamp = now.format("%Y%m%d").to_string();
        let region = if cfg.region.trim().is_empty() {
            "auto"
        } else {
            cfg.region.trim()
        };
        let service = "s3";

        let endpoint = cfg.endpoint.trim_end_matches('/');
        let host = endpoint
            .strip_prefix("https://")
            .or_else(|| endpoint.strip_prefix("http://"))
            .unwrap_or(endpoint)
            .split('/')
            .next()
            .unwrap_or(endpoint);

        let canonical_uri = format!(
            "/{}/{}",
            Self::percent_encode_uri_segment(cfg.bucket.trim_matches('/')),
            Self::percent_encode_path(key.trim_start_matches('/'))
        );
        let payload_hash = hex::encode(Sha256::digest(b""));
        let canonical_headers = format!(
            "host:{host}\nx-amz-content-sha256:{payload_hash}\nx-amz-date:{amz_date}\n"
        );
        let signed_headers = "host;x-amz-content-sha256;x-amz-date";
        let canonical_request = format!(
            "DELETE\n{canonical_uri}\n\n{canonical_headers}\n{signed_headers}\n{payload_hash}"
        );
        let canonical_hash = hex::encode(Sha256::digest(canonical_request.as_bytes()));
        let credential_scope = format!("{date_stamp}/{region}/{service}/aws4_request");
        let string_to_sign = format!(
            "AWS4-HMAC-SHA256\n{amz_date}\n{credential_scope}\n{canonical_hash}"
        );

        let k_date = Self::hmac_sha256(format!("AWS4{}", cfg.secret_key).as_bytes(), date_stamp.as_bytes());
        let k_region = Self::hmac_sha256(&k_date, region.as_bytes());
        let k_service = Self::hmac_sha256(&k_region, service.as_bytes());
        let k_signing = Self::hmac_sha256(&k_service, b"aws4_request");
        let signature = hex::encode(Self::hmac_sha256(&k_signing, string_to_sign.as_bytes()));

        let authorization = format!(
            "AWS4-HMAC-SHA256 Credential={}/{}, SignedHeaders={}, Signature={}",
            cfg.access_key, credential_scope, signed_headers, signature
        );

        let url = format!("{endpoint}{canonical_uri}");
        let resp = self
            .http
            .delete(&url)
            .header("x-amz-content-sha256", &payload_hash)
            .header("x-amz-date", &amz_date)
            .header("Authorization", authorization)
            .send()
            .await
            .map_err(|_| DomainError::ServiceUnavailable("Ошибка связи с S3-буфером".into()))?;

        if !resp.status().is_success() && resp.status().as_u16() != 404 {
            return Err(DomainError::ServiceUnavailable(
                "Не удалось удалить файл из S3-буфера".into(),
            ));
        }
        Ok(())
    }

    async fn head_s3_object(&self, cfg: &SocialS3Config, key: &str) -> Result<Option<i64>, DomainError> {
        let now = Utc::now();
        let amz_date = now.format("%Y%m%dT%H%M%SZ").to_string();
        let date_stamp = now.format("%Y%m%d").to_string();
        let region = if cfg.region.trim().is_empty() {
            "auto"
        } else {
            cfg.region.trim()
        };
        let service = "s3";

        let endpoint = cfg.endpoint.trim_end_matches('/');
        let host = endpoint
            .strip_prefix("https://")
            .or_else(|| endpoint.strip_prefix("http://"))
            .unwrap_or(endpoint)
            .split('/')
            .next()
            .unwrap_or(endpoint);

        let canonical_uri = format!(
            "/{}/{}",
            Self::percent_encode_uri_segment(cfg.bucket.trim_matches('/')),
            Self::percent_encode_path(key.trim_start_matches('/'))
        );
        let payload_hash = hex::encode(Sha256::digest(b""));
        let canonical_headers = format!(
            "host:{host}\nx-amz-content-sha256:{payload_hash}\nx-amz-date:{amz_date}\n"
        );
        let signed_headers = "host;x-amz-content-sha256;x-amz-date";
        let canonical_request = format!(
            "HEAD\n{canonical_uri}\n\n{canonical_headers}\n{signed_headers}\n{payload_hash}"
        );
        let canonical_hash = hex::encode(Sha256::digest(canonical_request.as_bytes()));
        let credential_scope = format!("{date_stamp}/{region}/{service}/aws4_request");
        let string_to_sign = format!(
            "AWS4-HMAC-SHA256\n{amz_date}\n{credential_scope}\n{canonical_hash}"
        );

        let k_date = Self::hmac_sha256(format!("AWS4{}", cfg.secret_key).as_bytes(), date_stamp.as_bytes());
        let k_region = Self::hmac_sha256(&k_date, region.as_bytes());
        let k_service = Self::hmac_sha256(&k_region, service.as_bytes());
        let k_signing = Self::hmac_sha256(&k_service, b"aws4_request");
        let signature = hex::encode(Self::hmac_sha256(&k_signing, string_to_sign.as_bytes()));

        let authorization = format!(
            "AWS4-HMAC-SHA256 Credential={}/{}, SignedHeaders={}, Signature={}",
            cfg.access_key, credential_scope, signed_headers, signature
        );

        let url = format!("{endpoint}{canonical_uri}");
        let resp = self
            .http
            .head(&url)
            .header("x-amz-content-sha256", &payload_hash)
            .header("x-amz-date", &amz_date)
            .header("Authorization", authorization)
            .send()
            .await
            .map_err(|_| DomainError::ServiceUnavailable("Ошибка связи с внешним S3-буфером".into()))?;

        if resp.status().as_u16() == 404 {
            return Ok(None);
        }
        if !resp.status().is_success() {
            return Err(DomainError::ServiceUnavailable(
                "Не удалось проверить загруженный файл в S3-буфере".into(),
            ));
        }
        let len = resp
            .headers()
            .get(reqwest::header::CONTENT_LENGTH)
            .and_then(|v| v.to_str().ok())
            .and_then(|s| s.parse::<i64>().ok())
            .unwrap_or(0);
        Ok(Some(len))
    }
}

#[async_trait]
impl SocialMediaStoragePort for SocialBufferStorage {
    fn prepare_presigned_upload(
        &self,
        asset_id: Uuid,
        s3_key: &str,
        _mime_type: &str,
    ) -> Result<(String, String, bool), DomainError> {
        let upload_url = format!("/api/v1/master/social-media/{asset_id}/upload");
        if let Some(cfg) = &self.s3 {
            // Загружаем через same-origin прокси сервера в R2 (работает без CORS и при любых ограничениях
            // провайдеров РФ + автоматически парсит размеры MP4). Для предпросмотра используем
            // авторизованный маршрут /preview, а для соцсетей — свежий Presigned GET или public_base_url.
            let preview_or_pub = match cfg.public_base_url.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
                Some(base) => format!("{}/{}", base.trim_end_matches('/'), s3_key.trim_start_matches('/')),
                None => format!("/api/v1/master/social-media/{asset_id}/preview"),
            };
            return Ok((preview_or_pub, upload_url, false));
        }
        let public_url = format!("{}/api/v1/media/{}", self.public_app_url, asset_id);
        Ok((public_url, upload_url, false))
    }

    async fn store_fallback_bytes(
        &self,
        asset_id: Uuid,
        s3_key: &str,
        mime_type: &str,
        bytes: Vec<u8>,
    ) -> Result<String, DomainError> {
        if let Some(cfg) = &self.s3 {
            self.put_s3_object(cfg, s3_key, mime_type, bytes).await?;
            let preview_or_pub = match cfg.public_base_url.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
                Some(base) => format!("{}/{}", base.trim_end_matches('/'), s3_key.trim_start_matches('/')),
                None => format!("/api/v1/master/social-media/{asset_id}/preview"),
            };
            return Ok(preview_or_pub);
        }

        let size_bytes = bytes.len() as i32;
        sqlx::query(
            r#"
            INSERT INTO media_assets (id, master_id, content_type, size_bytes, data)
            SELECT id, master_id, $2, $3, $4
            FROM social_media_assets
            WHERE id = $1
            ON CONFLICT (id) DO UPDATE
            SET content_type = EXCLUDED.content_type,
                size_bytes = EXCLUDED.size_bytes,
                data = EXCLUDED.data
            "#,
        )
        .bind(asset_id)
        .bind(mime_type)
        .bind(size_bytes)
        .bind(bytes)
        .execute(&self.pool)
        .await
        .map_err(|_| DomainError::Internal("fallback social media store failed".into()))?;

        Ok(format!("{}/api/v1/media/{}", self.public_app_url, asset_id))
    }

    async fn verify_uploaded_object(
        &self,
        s3_key: &str,
        max_bytes: i64,
    ) -> Result<Option<i64>, DomainError> {
        let Some(cfg) = &self.s3 else {
            return Ok(None);
        };
        let Some(actual_bytes) = self.head_s3_object(cfg, s3_key).await? else {
            return Err(DomainError::Validation(
                "Файл не найден в хранилище — повторите загрузку".into(),
            ));
        };
        if actual_bytes <= 0 || actual_bytes > max_bytes {
            let _ = self.delete_s3_object(cfg, s3_key).await;
            return Err(DomainError::Validation(format!(
                "Размер загруженного файла превышает лимит ({} МБ)",
                max_bytes / (1024 * 1024)
            )));
        }
        Ok(Some(actual_bytes))
    }

    async fn delete_buffer_object(&self, s3_key: &str, public_url: &str) -> Result<(), DomainError> {
        if let Some(cfg) = &self.s3 {
            self.delete_s3_object(cfg, s3_key).await?;
            return Ok(());
        }
        if let Some(id_str) = public_url.rsplit("/api/v1/media/").next() {
            if let Ok(id) = Uuid::parse_str(id_str.trim()) {
                sqlx::query("DELETE FROM media_assets WHERE id = $1")
                    .bind(id)
                    .execute(&self.pool)
                    .await
                    .map_err(|_| DomainError::Internal("fallback social media delete failed".into()))?;
            }
        }
        Ok(())
    }

    fn resolve_delivery_url(
        &self,
        s3_key: &str,
        fallback_public_url: &str,
        expires_secs: u64,
    ) -> String {
        if let Some(cfg) = &self.s3 {
            if let Some(base) = cfg
                .public_base_url
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
            {
                return format!("{}/{}", base.trim_end_matches('/'), s3_key.trim_start_matches('/'));
            }
            return Self::build_presigned_get_url(cfg, s3_key, expires_secs);
        }
        fallback_public_url.to_string()
    }

    fn is_external_s3_configured(&self) -> bool {
        self.s3.is_some()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generates_valid_sigv4_presigned_put_and_get_urls() {
        let cfg = SocialS3Config {
            endpoint: "https://acct123.r2.cloudflarestorage.com".into(),
            bucket: "mp-social-buffer".into(),
            region: "auto".into(),
            access_key: "AKIA_TEST".into(),
            secret_key: "SECRET_TEST".into(),
            public_base_url: None,
        };
        let put_url = SocialBufferStorage::build_presigned_put_url(
            &cfg,
            "tmp-posts/master-1/asset-1.mp4",
            600,
        );
        assert!(put_url.starts_with(
            "https://acct123.r2.cloudflarestorage.com/mp-social-buffer/tmp-posts/master-1/asset-1.mp4?"
        ));
        assert!(put_url.contains("X-Amz-Algorithm=AWS4-HMAC-SHA256"));
        assert!(put_url.contains("X-Amz-Expires=600"));
        assert!(put_url.contains("X-Amz-Signature="));

        let get_url = SocialBufferStorage::build_presigned_get_url(
            &cfg,
            "tmp-posts/master-1/asset-1.mp4",
            3600,
        );
        assert!(get_url.contains("X-Amz-Expires=3600"));
        assert!(get_url.contains("X-Amz-Signature="));
        assert_ne!(put_url, get_url);
    }
}
