# E10 — Мультиканальные анонсы и контент-календарь (кросспостинг в соцсети)

- **Статус:** `in_progress`
- **Покрытие:** нативный кросспостинг в соцсети (Telegram-канал, Telegram Stories, сообщество ВКонтакте, Instagram Post / Story / Reels), контент-календарь до 14 дней, временный S3-буфер с немедленной очисткой после публикации (Cloudflare R2 / S3 SigV4), клиентский Canvas-генератор чередующихся подложек, агент-готовое API (`social:read`, `social:write`, `social:draft`)

## Задачи

- [ ] Миграция `20270102090000_social_crossposting.sql`: `social_accounts` (AES-256-GCM токены), `social_media_assets` (TTL ≤ 14 дней), расширение `announcements` (`status`, `scheduled_at`, `media_ids`, `channels_config`), `social_post_deliveries`, расширение `jobs.job_type` (`publish_social_post`, `poll_ig_container`, `refresh_social_token`)
- [ ] Слой `domain/social` + `application/social`: шифрование токенов через `ring::aead` AES-256-GCM, presigned S3 PUT URL для буфера медиа (до 14 дней, фото ≤ 10 МБ, видео ≤ 50 МБ) и немедленное удаление из буфера после публикации всех каналов
- [ ] Нативные коннекторы (`crates/infrastructure/src/social/`):
  - Telegram-канал (Bot API: текст, фото, видео с парсером MP4 `tkhd`/`mvhd` для `width`/`height`/`duration`/`supports_streaming`, проверка лимитов 50 МБ и 1024 знака)
  - Telegram Stories (`business_connection_id` + `postStory` + кликабельная область `StoryArea`)
  - ВКонтакте сообщество (бессрочный ключ сообщества `vk1.a.*` для `wall.post` + `photos.getMessagesUploadServer`/`saveMessagesPhoto`, опционально VK ID с автообновлением для `video.save`, проверка поля `error` внутри HTTP 200)
  - Instagram Graph API (Post / Story / Reels: OAuth, автообновление 60-дневного токена, асинхронный цикл контейнеров `POST /media` → `poll_ig_container` → `media_publish`)
- [ ] HTTP-маршруты + OpenAPI 3.1 + TS-схема + фоновый воркер планировщика и рефреша токенов (`jobs_worker.rs`), скоупы ИИ-агента `social:read` / `social:write` / `social:draft` (черновики на подтверждение мастера и запланированные публикации), обновление `docs/architecture-map.md` и `.env.example`
- [ ] UI раздела «Анонсы»: вкладки «Лента и 14-дневный план» / «Каналы соцсетей», единый редактор поста с галочками площадок, валидацией длины текста, планированием до 14 дней, дублированием и встроенным клиентским `<canvas>`-генератором чередующихся текстовых подложек `1080×1920` («Светлая / Тёмная / Нефрит»)
- [ ] Интеграционные тесты PostgreSQL (`smoke.rs`), Playwright E2E + WCAG AA + скриншоты

## Обязательные аудиты перед закрытием

- [ ] **Технический аудит (`opencode-go/deepseek-v4.1-flash`):** `pending`
- [ ] **Визуальный аудит (субагент `reviewer` по скриншотам CI):** `pending`
