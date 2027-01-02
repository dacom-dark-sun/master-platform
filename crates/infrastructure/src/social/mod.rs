pub mod cipher;

use async_trait::async_trait;
use chrono::{DateTime, Duration as ChronoDuration, Utc};
use master_platform_domain::social::{
    InstagramOAuthAccount, SocialAccountSecrets, SocialMediaKind, SocialPlatform, SocialPost,
    SocialPostKind, SocialPostTarget, SocialPublishOutcome, SocialPublisherPort,
};
use serde_json::{json, Value};
use std::time::Duration;

/// Нативный мультиканальный публикатор (Telegram-канал, Telegram Stories, ВК сообщество, Instagram Graph API).
#[derive(Clone)]
pub struct NativeSocialPublisher {
    http: reqwest::Client,
    platform_telegram_bot_token: Option<String>,
    vk_client_id: Option<String>,
    instagram_client_id: Option<String>,
    instagram_client_secret: Option<String>,
    dev_sandbox: bool,
}

impl NativeSocialPublisher {
    pub fn new(
        platform_telegram_bot_token: Option<String>,
        vk_client_id: Option<String>,
        instagram_client_id: Option<String>,
        instagram_client_secret: Option<String>,
        dev_sandbox: bool,
    ) -> Self {
        let http = reqwest::Client::builder()
            .timeout(Duration::from_secs(45))
            .build()
            .expect("social publisher reqwest client");
        Self {
            http,
            platform_telegram_bot_token,
            vk_client_id,
            instagram_client_id,
            instagram_client_secret,
            dev_sandbox,
        }
    }

    fn percent_encode(val: &str) -> String {
        let mut out = String::with_capacity(val.len());
        for b in val.bytes() {
            match b {
                b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                    out.push(b as char)
                }
                _ => out.push_str(&format!("%{b:02X}")),
            }
        }
        out
    }

    fn effective_text<'a>(post: &'a SocialPost, target: &'a SocialPostTarget) -> &'a str {
        target
            .caption_override
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| post.body.trim())
    }

    async fn publish_telegram_channel(
        &self,
        post: &SocialPost,
        target: &SocialPostTarget,
        account: &SocialAccountSecrets,
        decrypted_access: &str,
    ) -> Result<SocialPublishOutcome, String> {
        let bot_token = if !decrypted_access.trim().is_empty() {
            decrypted_access.trim()
        } else {
            self.platform_telegram_bot_token
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .ok_or_else(|| "Токен Telegram-бота не настроен на сервере".to_string())?
        };
        let chat_id = account.account.external_id.trim();
        let text = Self::effective_text(post, target);

        let (method, payload) = if post.media.is_empty() {
            (
                "sendMessage",
                json!({
                    "chat_id": chat_id,
                    "text": text,
                }),
            )
        } else if post.media.len() == 1 {
            let m = &post.media[0];
            match m.media_kind {
                SocialMediaKind::Image => (
                    "sendPhoto",
                    json!({
                        "chat_id": chat_id,
                        "photo": m.public_url,
                        "caption": text,
                    }),
                ),
                SocialMediaKind::Video => {
                    let mut body = json!({
                        "chat_id": chat_id,
                        "video": m.public_url,
                        "caption": text,
                        "supports_streaming": true,
                    });
                    if let Some(w) = m.width {
                        body["width"] = json!(w);
                    }
                    if let Some(h) = m.height {
                        body["height"] = json!(h);
                    }
                    if let Some(d) = m.duration_sec {
                        body["duration"] = json!(d);
                    }
                    ("sendVideo", body)
                }
            }
        } else {
            let media_arr: Vec<Value> = post
                .media
                .iter()
                .enumerate()
                .map(|(idx, m)| {
                    let mut item = match m.media_kind {
                        SocialMediaKind::Image => json!({
                            "type": "photo",
                            "media": m.public_url,
                        }),
                        SocialMediaKind::Video => {
                            let mut v = json!({
                                "type": "video",
                                "media": m.public_url,
                                "supports_streaming": true,
                            });
                            if let Some(w) = m.width {
                                v["width"] = json!(w);
                            }
                            if let Some(h) = m.height {
                                v["height"] = json!(h);
                            }
                            if let Some(d) = m.duration_sec {
                                v["duration"] = json!(d);
                            }
                            v
                        }
                    };
                    if idx == 0 && !text.is_empty() {
                        item["caption"] = json!(text);
                    }
                    item
                })
                .collect();
            (
                "sendMediaGroup",
                json!({
                    "chat_id": chat_id,
                    "media": media_arr,
                }),
            )
        };

        let url = format!("https://api.telegram.org/bot{bot_token}/{method}");
        let resp = self
            .http
            .post(&url)
            .json(&payload)
            .send()
            .await
            .map_err(|_| "Ошибка соединения с Telegram Bot API".to_string())?;
        let data: Value = resp
            .json()
            .await
            .map_err(|_| "Некорректный ответ Telegram Bot API".to_string())?;
        if data.get("ok").and_then(Value::as_bool) != Some(true) {
            let desc = data
                .get("description")
                .and_then(Value::as_str)
                .unwrap_or("Telegram отклонил публикацию");
            return Err(format!("Telegram: {desc}"));
        }

        let msg_id = data
            .pointer("/result/message_id")
            .or_else(|| data.pointer("/result/0/message_id"))
            .and_then(Value::as_i64)
            .map(|id| id.to_string())
            .unwrap_or_else(|| "sent".to_string());
        let external_url = chat_id
            .strip_prefix('@')
            .map(|u| format!("https://t.me/{u}/{msg_id}"));

        Ok(SocialPublishOutcome::Published {
            external_post_id: msg_id,
            external_url,
        })
    }

    async fn publish_telegram_story(
        &self,
        post: &SocialPost,
        target: &SocialPostTarget,
        account: &SocialAccountSecrets,
        decrypted_access: &str,
    ) -> Result<SocialPublishOutcome, String> {
        let bot_token = if !decrypted_access.trim().is_empty() {
            decrypted_access.trim()
        } else {
            self.platform_telegram_bot_token
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .ok_or_else(|| "Токен Telegram-бота не настроен на сервере".to_string())?
        };
        let Some(media) = post.media.first() else {
            return Err("Для Telegram Story требуется фото, видео или карточка-подложка".into());
        };
        let content = match media.media_kind {
            SocialMediaKind::Image => json!({ "type": "photo", "photo": media.public_url }),
            SocialMediaKind::Video => json!({ "type": "video", "video": media.public_url }),
        };
        let caption = Self::effective_text(post, target);
        let mut payload = json!({
            "business_connection_id": account.account.external_id.trim(),
            "content": content,
            "active_period": 86400,
            "post_to_chat_page": true,
        });
        if !caption.is_empty() {
            payload["caption"] = json!(caption.chars().take(200).collect::<String>());
        }
        // Кликабельная область ссылки в нижней трети истории (по опыту reels-factory/src/story-post.js).
        if let Some(link) = target.story_link_url.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
            payload["areas"] = json!([{
                "position": {
                    "x_percentage": 50.0,
                    "y_percentage": 82.0,
                    "width_percentage": 62.0,
                    "height_percentage": 7.0,
                    "rotation_angle": 0.0,
                    "corner_radius_percentage": 12.0,
                },
                "type": {
                    "type": "link",
                    "url": link,
                }
            }]);
        }

        let url = format!("https://api.telegram.org/bot{bot_token}/postStory");
        let resp = self
            .http
            .post(&url)
            .json(&payload)
            .send()
            .await
            .map_err(|_| "Ошибка соединения с Telegram Bot API (postStory)".to_string())?;
        let data: Value = resp
            .json()
            .await
            .map_err(|_| "Некорректный ответ Telegram postStory".to_string())?;
        if data.get("ok").and_then(Value::as_bool) != Some(true) {
            let desc = data
                .get("description")
                .and_then(Value::as_str)
                .unwrap_or("Telegram отклонил историю");
            return Err(format!("Telegram Stories: {desc}"));
        }
        let story_id = data
            .pointer("/result/id")
            .and_then(Value::as_i64)
            .map(|id| id.to_string())
            .unwrap_or_else(|| "story".to_string());
        Ok(SocialPublishOutcome::Published {
            external_post_id: story_id,
            external_url: None,
        })
    }

    async fn vk_call(
        &self,
        method: &str,
        token: &str,
        params: &[(&str, String)],
    ) -> Result<Value, String> {
        let mut form: Vec<(&str, String)> = Vec::with_capacity(params.len() + 2);
        form.extend_from_slice(params);
        form.push(("access_token", token.to_string()));
        form.push(("v", "5.199".to_string()));

        let url = format!("https://api.vk.com/method/{method}");
        let resp = self
            .http
            .post(&url)
            .form(&form)
            .send()
            .await
            .map_err(|_| format!("Ошибка сети при вызове ВКонтакте {method}"))?;
        let data: Value = resp
            .json()
            .await
            .map_err(|_| format!("Некорректный JSON от ВКонтакте {method}"))?;

        if let Some(err) = data.get("error") {
            let code = err.get("error_code").and_then(Value::as_i64).unwrap_or(0);
            let hint = match code {
                5 => "ключ доступа не принят ВКонтакте — переподключите канал",
                6 => "слишком много запросов к ВКонтакте — повторите позже",
                15 => "приложению не выдано нужное право доступа",
                27 => "метод недоступен ключу сообщества",
                214 => "нет прав на публикацию в этом сообществе",
                1051 => "ключ VK ID не публикует на стену — нужен ключ сообщества",
                _ => err
                    .get("error_msg")
                    .and_then(Value::as_str)
                    .unwrap_or("ВКонтакте отклонил запрос"),
            };
            return Err(format!("ВКонтакте (код {code}): {hint}"));
        }
        data.get("response")
            .cloned()
            .ok_or_else(|| format!("Пустой ответ ВКонтакте {method}"))
    }

    fn build_multipart_file(field_name: &str, filename: &str, mime: &str, bytes: &[u8]) -> (String, Vec<u8>) {
        let boundary = format!("----mpSocialBoundary{}", uuid::Uuid::now_v7().simple());
        let mut body = Vec::with_capacity(bytes.len() + 256);
        body.extend_from_slice(format!("--{boundary}\r\n").as_bytes());
        body.extend_from_slice(
            format!(
                "Content-Disposition: form-data; name=\"{field_name}\"; filename=\"{filename}\"\r\nContent-Type: {mime}\r\n\r\n"
            )
            .as_bytes(),
        );
        body.extend_from_slice(bytes);
        body.extend_from_slice(format!("\r\n--{boundary}--\r\n").as_bytes());
        (format!("multipart/form-data; boundary={boundary}"), body)
    }

    async fn publish_vk_group(
        &self,
        post: &SocialPost,
        target: &SocialPostTarget,
        account: &SocialAccountSecrets,
        community_token: &str,
        vk_user_token: Option<&str>,
    ) -> Result<SocialPublishOutcome, String> {
        let group_id = account.account.external_id.trim().trim_start_matches('-');
        let text = Self::effective_text(post, target);
        let mut attachments: Vec<String> = Vec::new();

        for (idx, media) in post.media.iter().enumerate() {
            // Забираем байты из временного буфера для загрузки в ВКонтакте.
            let file_bytes = self
                .http
                .get(&media.public_url)
                .send()
                .await
                .map_err(|_| "Не удалось скачать медиафайл из буфера для ВКонтакте".to_string())?
                .error_for_status()
                .map_err(|_| "Медиафайл в буфере недоступен для ВКонтакте".to_string())?
                .bytes()
                .await
                .map_err(|_| "Ошибка чтения байтов медиафайла для ВКонтакте".to_string())?;

            match media.media_kind {
                SocialMediaKind::Image => {
                    // Проверенный патч ~/postiz/patches/vk.provider.js:
                    // ключу сообщества доступен строго photos.getMessagesUploadServer(peer_id=0) + saveMessagesPhoto.
                    let up_srv = self
                        .vk_call(
                            "photos.getMessagesUploadServer",
                            community_token,
                            &[("peer_id", "0".to_string())],
                        )
                        .await?;
                    let upload_url = up_srv
                        .get("upload_url")
                        .and_then(Value::as_str)
                        .ok_or_else(|| "ВКонтакте не вернул upload_url для фото".to_string())?;
                    let (ct, mp_body) = Self::build_multipart_file(
                        "photo",
                        &format!("photo_{idx}.jpg"),
                        &media.mime_type,
                        &file_bytes,
                    );
                    let up_res: Value = self
                        .http
                        .post(upload_url)
                        .header("Content-Type", ct)
                        .body(mp_body)
                        .send()
                        .await
                        .map_err(|_| "Ошибка загрузки фото на сервер ВКонтакте".to_string())?
                        .json()
                        .await
                        .map_err(|_| "Некорректный ответ upload_url ВКонтакте".to_string())?;

                    let photo_str = up_res
                        .get("photo")
                        .and_then(Value::as_str)
                        .unwrap_or("")
                        .to_string();
                    let server_str = up_res
                        .get("server")
                        .and_then(|v| v.as_i64().map(|n| n.to_string()).or_else(|| v.as_str().map(str::to_string)))
                        .unwrap_or_default();
                    let hash_str = up_res
                        .get("hash")
                        .and_then(Value::as_str)
                        .unwrap_or("")
                        .to_string();
                    if photo_str.is_empty() || photo_str == "[]" {
                        return Err("ВКонтакте отклонил загруженное фото".into());
                    }

                    let saved = self
                        .vk_call(
                            "photos.saveMessagesPhoto",
                            community_token,
                            &[
                                ("photo", photo_str),
                                ("server", server_str),
                                ("hash", hash_str),
                            ],
                        )
                        .await?;
                    let first = saved
                        .as_array()
                        .and_then(|a| a.first())
                        .ok_or_else(|| "ВКонтакте не сохранил фото".to_string())?;
                    let owner = first.get("owner_id").and_then(Value::as_i64).unwrap_or(0);
                    let pid = first.get("id").and_then(Value::as_i64).unwrap_or(0);
                    attachments.push(format!("photo{owner}_{pid}"));
                }
                SocialMediaKind::Video => {
                    let Some(user_tok) = vk_user_token.filter(|s| !s.trim().is_empty()) else {
                        return Err(
                            "Для публикации видео в ВКонтакте добавьте токен VK ID в настройках канала"
                                .into(),
                        );
                    };
                    let save_res = self
                        .vk_call(
                            "video.save",
                            user_tok,
                            &[
                                ("group_id", group_id.to_string()),
                                ("name", post.title.clone()),
                                ("description", text.to_string()),
                                ("wallpost", "0".to_string()),
                            ],
                        )
                        .await?;
                    let upload_url = save_res
                        .get("upload_url")
                        .and_then(Value::as_str)
                        .ok_or_else(|| "ВКонтакте не вернул upload_url для видео".to_string())?;
                    let owner_id = save_res.get("owner_id").and_then(Value::as_i64).unwrap_or(0);
                    let video_id = save_res.get("video_id").and_then(Value::as_i64).unwrap_or(0);

                    let (ct, mp_body) = Self::build_multipart_file(
                        "video_file",
                        &format!("video_{idx}.mp4"),
                        &media.mime_type,
                        &file_bytes,
                    );
                    let up_resp = self
                        .http
                        .post(upload_url)
                        .header("Content-Type", ct)
                        .body(mp_body)
                        .send()
                        .await
                        .map_err(|_| "Ошибка загрузки видео на сервер ВКонтакте".to_string())?;
                    if !up_resp.status().is_success() {
                        return Err("Сервер ВКонтакте отклонил видеофайл".into());
                    }
                    attachments.push(format!("video{owner_id}_{video_id}"));
                }
            }
        }

        let mut wall_params = vec![
            ("owner_id", format!("-{group_id}")),
            ("from_group", "1".to_string()),
            ("message", text.to_string()),
        ];
        if !attachments.is_empty() {
            wall_params.push(("attachments", attachments.join(",")));
        }
        let posted = self
            .vk_call("wall.post", community_token, &wall_params)
            .await?;
        let post_id = posted
            .get("post_id")
            .and_then(Value::as_i64)
            .map(|id| id.to_string())
            .unwrap_or_else(|| "posted".to_string());
        let external_url = Some(format!("https://vk.com/wall-{group_id}_{post_id}"));

        Ok(SocialPublishOutcome::Published {
            external_post_id: post_id,
            external_url,
        })
    }

    async fn ig_publish_container(
        &self,
        ig_user_id: &str,
        access_token: &str,
        container_id: &str,
    ) -> Result<SocialPublishOutcome, String> {
        let pub_url = format!("https://graph.instagram.com/v21.0/{ig_user_id}/media_publish");
        let resp = self
            .http
            .post(&pub_url)
            .form(&[
                ("creation_id", container_id.to_string()),
                ("access_token", access_token.to_string()),
            ])
            .send()
            .await
            .map_err(|_| "Ошибка соединения с Instagram Graph API (media_publish)".to_string())?;
        let data: Value = resp
            .json()
            .await
            .map_err(|_| "Некорректный ответ Instagram media_publish".to_string())?;
        if let Some(err) = data.get("error") {
            let msg = err
                .get("message")
                .and_then(Value::as_str)
                .unwrap_or("Instagram отклонил публикацию контейнера");
            return Err(format!("Instagram: {msg}"));
        }
        let media_id = data
            .get("id")
            .and_then(Value::as_str)
            .ok_or_else(|| "Instagram не вернул id опубликованного поста".to_string())?
            .to_string();

        // Пытаемся получить permalink (не критично, если недоступен для Stories).
        let external_url = match self
            .http
            .get(format!("https://graph.instagram.com/v21.0/{media_id}"))
            .query(&[("fields", "permalink"), ("access_token", access_token)])
            .send()
            .await
        {
            Ok(r) => r
                .json::<Value>()
                .await
                .ok()
                .and_then(|v| v.get("permalink").and_then(Value::as_str).map(str::to_string)),
            Err(_) => None,
        };

        Ok(SocialPublishOutcome::Published {
            external_post_id: media_id,
            external_url,
        })
    }

    async fn publish_instagram(
        &self,
        post: &SocialPost,
        target: &SocialPostTarget,
        account: &SocialAccountSecrets,
        access_token: &str,
    ) -> Result<SocialPublishOutcome, String> {
        let ig_id = account.account.external_id.trim();
        let caption = Self::effective_text(post, target);
        if post.media.is_empty() {
            return Err(
                "Для Instagram требуется фото, видео или сгенерированная карточка-подложка".into(),
            );
        }

        let create_url = format!("https://graph.instagram.com/v21.0/{ig_id}/media");

        // Карусель (2..10 медиа в ленту)
        if target.post_kind == SocialPostKind::Post && post.media.len() > 1 {
            let mut child_ids = Vec::with_capacity(post.media.len());
            let mut has_video = false;
            for m in &post.media {
                let mut params = vec![
                    ("is_carousel_item", "true".to_string()),
                    ("access_token", access_token.to_string()),
                ];
                match m.media_kind {
                    SocialMediaKind::Image => params.push(("image_url", m.public_url.clone())),
                    SocialMediaKind::Video => {
                        has_video = true;
                        params.push(("media_type", "VIDEO".to_string()));
                        params.push(("video_url", m.public_url.clone()));
                    }
                }
                let data: Value = self
                    .http
                    .post(&create_url)
                    .form(&params)
                    .send()
                    .await
                    .map_err(|_| "Ошибка создания слайда карусели Instagram".to_string())?
                    .json()
                    .await
                    .map_err(|_| "Некорректный ответ слайда карусели Instagram".to_string())?;
                if let Some(err) = data.get("error") {
                    let msg = err.get("message").and_then(Value::as_str).unwrap_or("ошибка слайда");
                    return Err(format!("Instagram: {msg}"));
                }
                let cid = data
                    .get("id")
                    .and_then(Value::as_str)
                    .ok_or_else(|| "Instagram не вернул id слайда".to_string())?;
                child_ids.push(cid.to_string());
            }

            let parent_data: Value = self
                .http
                .post(&create_url)
                .form(&[
                    ("media_type", "CAROUSEL".to_string()),
                    ("children", child_ids.join(",")),
                    ("caption", caption.to_string()),
                    ("access_token", access_token.to_string()),
                ])
                .send()
                .await
                .map_err(|_| "Ошибка создания контейнера карусели Instagram".to_string())?
                .json()
                .await
                .map_err(|_| "Некорректный ответ контейнера карусели Instagram".to_string())?;
            if let Some(err) = parent_data.get("error") {
                let msg = err.get("message").and_then(Value::as_str).unwrap_or("ошибка карусели");
                return Err(format!("Instagram: {msg}"));
            }
            let parent_id = parent_data
                .get("id")
                .and_then(Value::as_str)
                .ok_or_else(|| "Instagram не вернул id контейнера карусели".to_string())?
                .to_string();
            if has_video {
                return Ok(SocialPublishOutcome::PendingContainer {
                    container_id: parent_id,
                    poll_after_secs: 15,
                });
            }
            return self.ig_publish_container(ig_id, access_token, &parent_id).await;
        }

        // Одиночный Post / Story / Reel
        let media = &post.media[0];
        let mut params = vec![("access_token", access_token.to_string())];
        let needs_poll = match (target.post_kind, media.media_kind) {
            (SocialPostKind::Post, SocialMediaKind::Image) => {
                params.push(("image_url", media.public_url.clone()));
                if !caption.is_empty() {
                    params.push(("caption", caption.to_string()));
                }
                false
            }
            (SocialPostKind::Post, SocialMediaKind::Video) | (SocialPostKind::Reel, _) => {
                params.push(("media_type", "REELS".to_string()));
                params.push(("video_url", media.public_url.clone()));
                params.push(("share_to_feed", "true".to_string()));
                if !caption.is_empty() {
                    params.push(("caption", caption.to_string()));
                }
                true
            }
            (SocialPostKind::Story, SocialMediaKind::Image) => {
                params.push(("media_type", "STORIES".to_string()));
                params.push(("image_url", media.public_url.clone()));
                false
            }
            (SocialPostKind::Story, SocialMediaKind::Video) => {
                params.push(("media_type", "STORIES".to_string()));
                params.push(("video_url", media.public_url.clone()));
                true
            }
        };

        let data: Value = self
            .http
            .post(&create_url)
            .form(&params)
            .send()
            .await
            .map_err(|_| "Ошибка создания контейнера Instagram Graph API".to_string())?
            .json()
            .await
            .map_err(|_| "Некорректный ответ создания контейнера Instagram".to_string())?;
        if let Some(err) = data.get("error") {
            let msg = err
                .get("message")
                .and_then(Value::as_str)
                .unwrap_or("Instagram отклонил медиафайл");
            if msg.contains("Fwdproxy") || msg.contains("download") {
                return Err(format!(
                    "Instagram не смог скачать медиафайл (проверьте зарубежный S3-буфер R2): {msg}"
                ));
            }
            return Err(format!("Instagram: {msg}"));
        }
        let container_id = data
            .get("id")
            .and_then(Value::as_str)
            .ok_or_else(|| "Instagram не вернул id контейнера".to_string())?
            .to_string();

        if needs_poll {
            return Ok(SocialPublishOutcome::PendingContainer {
                container_id,
                poll_after_secs: 15,
            });
        }
        self.ig_publish_container(ig_id, access_token, &container_id).await
    }
}

#[async_trait]
impl SocialPublisherPort for NativeSocialPublisher {
    async fn publish_target(
        &self,
        post: &SocialPost,
        target: &SocialPostTarget,
        account: &SocialAccountSecrets,
        decrypted_access: &str,
        decrypted_secondary: Option<&str>,
    ) -> Result<SocialPublishOutcome, String> {
        if self.dev_sandbox {
            tracing::info!(
                platform = target.platform.as_str(),
                kind = target.post_kind.as_str(),
                "sandbox social publish executed"
            );
            if target.platform == SocialPlatform::Instagram
                && target.post_kind == SocialPostKind::Reel
            {
                return Ok(SocialPublishOutcome::PendingContainer {
                    container_id: format!("ig-sandbox-{}", target.id.simple()),
                    poll_after_secs: 0,
                });
            }
            let fake_id = format!("sandbox-{}", &target.id.simple().to_string()[..8]);
            let fake_url = match target.platform {
                SocialPlatform::TelegramChannel => Some(format!("https://t.me/sandbox/{fake_id}")),
                SocialPlatform::VkGroup => Some(format!(
                    "https://vk.com/wall-{}_{fake_id}",
                    account.account.external_id.trim_start_matches('-')
                )),
                SocialPlatform::Instagram => Some(format!("https://instagram.com/p/{fake_id}/")),
                SocialPlatform::TelegramStories => None,
            };
            return Ok(SocialPublishOutcome::Published {
                external_post_id: fake_id,
                external_url: fake_url,
            });
        }

        match target.platform {
            SocialPlatform::TelegramChannel => {
                self.publish_telegram_channel(post, target, account, decrypted_access)
                    .await
            }
            SocialPlatform::TelegramStories => {
                self.publish_telegram_story(post, target, account, decrypted_access)
                    .await
            }
            SocialPlatform::VkGroup => {
                self.publish_vk_group(post, target, account, decrypted_access, decrypted_secondary)
                    .await
            }
            SocialPlatform::Instagram => {
                self.publish_instagram(post, target, account, decrypted_access)
                    .await
            }
        }
    }

    async fn poll_instagram_container(
        &self,
        account: &SocialAccountSecrets,
        decrypted_access: &str,
        container_id: &str,
    ) -> Result<SocialPublishOutcome, String> {
        if self.dev_sandbox {
            let fake_id = format!("ig-pub-{}", &container_id.chars().take(12).collect::<String>());
            return Ok(SocialPublishOutcome::Published {
                external_post_id: fake_id.clone(),
                external_url: Some(format!("https://instagram.com/reel/{fake_id}/")),
            });
        }

        let status_url = format!("https://graph.instagram.com/v21.0/{container_id}");
        let resp = self
            .http
            .get(&status_url)
            .query(&[
                ("fields", "status_code,status"),
                ("access_token", decrypted_access),
            ])
            .send()
            .await
            .map_err(|_| "Ошибка опроса статуса контейнера Instagram".to_string())?;
        let data: Value = resp
            .json()
            .await
            .map_err(|_| "Некорректный ответ статуса контейнера Instagram".to_string())?;
        let code = data
            .get("status_code")
            .and_then(Value::as_str)
            .unwrap_or("IN_PROGRESS");
        match code {
            "FINISHED" | "PUBLISHED" => {
                self.ig_publish_container(
                    account.account.external_id.trim(),
                    decrypted_access,
                    container_id,
                )
                .await
            }
            "IN_PROGRESS" => Ok(SocialPublishOutcome::PendingContainer {
                container_id: container_id.to_string(),
                poll_after_secs: 15,
            }),
            other => {
                let detail = data.get("status").and_then(Value::as_str).unwrap_or(other);
                Err(format!("Instagram отклонил обработку медиа ({other}): {detail}"))
            }
        }
    }

    async fn refresh_account_token(
        &self,
        account: &SocialAccountSecrets,
        decrypted_access: &str,
        decrypted_refresh: Option<&str>,
        _decrypted_secondary: Option<&str>,
    ) -> Result<Option<(String, Option<String>, DateTime<Utc>)>, String> {
        if self.dev_sandbox {
            return Ok(None);
        }
        match account.account.platform {
            SocialPlatform::Instagram => {
                let resp = self
                    .http
                    .get("https://graph.instagram.com/refresh_access_token")
                    .query(&[
                        ("grant_type", "ig_refresh_token"),
                        ("access_token", decrypted_access),
                    ])
                    .send()
                    .await
                    .map_err(|_| "Ошибка обновления токена Instagram".to_string())?;
                let data: Value = resp
                    .json()
                    .await
                    .map_err(|_| "Некорректный ответ refresh Instagram".to_string())?;
                let Some(new_tok) = data.get("access_token").and_then(Value::as_str) else {
                    return Err("Instagram не вернул обновлённый токен".into());
                };
                let expires_in = data
                    .get("expires_in")
                    .and_then(Value::as_i64)
                    .unwrap_or(60 * 86400);
                // Обновляем за 15 дней до истечения (45-й день из 60).
                let next_refresh = Utc::now() + ChronoDuration::seconds((expires_in - 15 * 86400).max(3600));
                Ok(Some((new_tok.to_string(), None, next_refresh)))
            }
            SocialPlatform::VkGroup => {
                let (Some(client_id), Some(ref_tok)) = (&self.vk_client_id, decrypted_refresh) else {
                    return Ok(None);
                };
                let resp = self
                    .http
                    .post("https://id.vk.com/oauth2/auth")
                    .form(&[
                        ("grant_type", "refresh_token"),
                        ("refresh_token", ref_tok),
                        ("client_id", client_id.as_str()),
                    ])
                    .send()
                    .await
                    .map_err(|_| "Ошибка обновления токена VK ID".to_string())?;
                let data: Value = resp
                    .json()
                    .await
                    .map_err(|_| "Некорректный ответ refresh VK ID".to_string())?;
                let Some(new_tok) = data.get("access_token").and_then(Value::as_str) else {
                    return Err("VK ID не вернул обновлённый токен".into());
                };
                let new_ref = data
                    .get("refresh_token")
                    .and_then(Value::as_str)
                    .map(str::to_string);
                let expires_in = data.get("expires_in").and_then(Value::as_i64).unwrap_or(3600);
                let next_refresh = Utc::now() + ChronoDuration::seconds((expires_in - 600).max(300));
                Ok(Some((new_tok.to_string(), new_ref, next_refresh)))
            }
            _ => Ok(None),
        }
    }

    fn instagram_oauth_start_url(&self, state: &str, redirect_uri: &str) -> Option<String> {
        let client_id = self.instagram_client_id.as_deref()?;
        let _secret = self.instagram_client_secret.as_deref()?;
        let scope = "instagram_business_basic,instagram_business_content_publish";
        Some(format!(
            "https://www.instagram.com/oauth/authorize?enable_fb_login=0&force_authentication=1&client_id={}&redirect_uri={}&response_type=code&scope={}&state={}",
            Self::percent_encode(client_id),
            Self::percent_encode(redirect_uri),
            Self::percent_encode(scope),
            Self::percent_encode(state),
        ))
    }

    async fn exchange_instagram_oauth_code(
        &self,
        code: &str,
        redirect_uri: &str,
    ) -> Result<InstagramOAuthAccount, String> {
        if self.dev_sandbox && code == "sandbox_ok" {
            return Ok(InstagramOAuthAccount {
                ig_user_id: "17841400999888777".to_string(),
                display_name: "@sandbox_ceramic_ig".to_string(),
                long_lived_token: "IG_SANDBOX_LONG_LIVED_TOKEN_60_DAYS".to_string(),
                expires_at: Utc::now() + ChronoDuration::days(45),
            });
        }
        let (Some(client_id), Some(client_secret)) = (
            self.instagram_client_id.as_deref(),
            self.instagram_client_secret.as_deref(),
        ) else {
            return Err("Instagram OAuth не настроен на сервере".into());
        };

        // 1. Обмен OAuth code на короткий токен.
        let tok_data: Value = self
            .http
            .post("https://api.instagram.com/oauth/access_token")
            .form(&[
                ("client_id", client_id),
                ("client_secret", client_secret),
                ("grant_type", "authorization_code"),
                ("redirect_uri", redirect_uri),
                ("code", code),
            ])
            .send()
            .await
            .map_err(|_| "Ошибка обмена OAuth-кода Instagram".to_string())?
            .json()
            .await
            .map_err(|_| "Некорректный ответ обмена OAuth-кода Instagram".to_string())?;
        let short_token = tok_data
            .get("access_token")
            .and_then(Value::as_str)
            .ok_or_else(|| "Instagram не вернул access_token".to_string())?;

        // 2. Обмен короткого токена на 60-дневный долгоживущий токен.
        let ll_data: Value = self
            .http
            .get("https://graph.instagram.com/access_token")
            .query(&[
                ("grant_type", "ig_exchange_token"),
                ("client_secret", client_secret),
                ("access_token", short_token),
            ])
            .send()
            .await
            .map_err(|_| "Ошибка получения 60-дневного токена Instagram".to_string())?
            .json()
            .await
            .map_err(|_| "Некорректный ответ ig_exchange_token Instagram".to_string())?;
        let long_lived = ll_data
            .get("access_token")
            .and_then(Value::as_str)
            .unwrap_or(short_token)
            .to_string();
        let expires_in = ll_data
            .get("expires_in")
            .and_then(Value::as_i64)
            .unwrap_or(60 * 86400);
        let refresh_at = Utc::now() + ChronoDuration::seconds((expires_in - 15 * 86400).max(3600));

        // 3. Чтение user_id и username бизнес-аккаунта.
        let me_data: Value = self
            .http
            .get("https://graph.instagram.com/v21.0/me")
            .query(&[
                ("fields", "user_id,username"),
                ("access_token", long_lived.as_str()),
            ])
            .send()
            .await
            .map_err(|_| "Ошибка чтения профиля Instagram".to_string())?
            .json()
            .await
            .map_err(|_| "Некорректный ответ профиля Instagram".to_string())?;
        let ig_user_id = me_data
            .get("user_id")
            .and_then(|v| v.as_str().map(str::to_string).or_else(|| v.as_i64().map(|n| n.to_string())))
            .or_else(|| {
                tok_data
                    .get("user_id")
                    .and_then(|v| v.as_str().map(str::to_string).or_else(|| v.as_i64().map(|n| n.to_string())))
            })
            .ok_or_else(|| "Instagram не вернул user_id аккаунта".to_string())?;
        let username = me_data
            .get("username")
            .and_then(Value::as_str)
            .map(|u| format!("@{u}"))
            .unwrap_or_else(|| format!("Instagram {ig_user_id}"));

        Ok(InstagramOAuthAccount {
            ig_user_id,
            display_name: username,
            long_lived_token: long_lived,
            expires_at: refresh_at,
        })
    }
}
