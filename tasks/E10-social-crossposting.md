# E10 — Мультиканальные анонсы и контент-календарь (кросспостинг в соцсети)

- **Статус:** `done`
- **Покрытие:** нативный кросспостинг в соцсети (Telegram-канал, Telegram Stories, сообщество ВКонтакте, Instagram Post / Story / Reels), контент-календарь до 14 дней, временный S3-буфер с немедленной очисткой после публикации (Cloudflare R2 / S3 SigV4), клиентский Canvas-генератор чередующихся подложек, агент-готовое API (`social:read`, `social:write`, `social:draft`)

## Задачи

- [x] Убрать со страницы входа `/` лишний чекбокс маркетинговых анонсов (оставить одно согласие 152-ФЗ на обработку ПДн)
- [x] Миграция `20270102090000_social_crossposting.sql`: нормализованные аддитивные таблицы `social_accounts` (AES-256-GCM токены), `social_media_assets` (буфер TTL 15 дней с немедленной очисткой), `social_posts` + `social_post_targets` (без мутации `announcements` для безопасного Expand-and-Contract), расширение `jobs.job_type`
- [x] Слой `domain/social` + `application/social`: парсер MP4 `tkhd`/`mvhd`, шифрование токенов через `ring::aead` AES-256-GCM, presigned S3 PUT URL для буфера медиа (фото ≤ 10 МБ, видео ≤ 50 МБ, 55 МБ лимит тела на fallback) и безопасная очистка буфера с проверкой переиспользования
- [x] Нативные коннекторы (`crates/infrastructure/src/social/`):
  - Telegram-канал (Bot API: текст, фото, видео с `width`/`height`/`duration`/`supports_streaming`, проверка лимитов 50 МБ и 1024 знака)
  - Telegram Stories (`business_connection_id` + `postStory` + кликабельная область `StoryArea`)
  - ВКонтакте сообщество (бессрочный ключ сообщества `vk1.a.*` для `wall.post` + `photos.getMessagesUploadServer`/`saveMessagesPhoto`, опционально VK ID с автообновлением для `video.save`, проверка поля `error` внутри HTTP 200)
  - Instagram Graph API (Post / Story / Reels: OAuth `oauth-start`/`oauth-callback`, ручной ввод токена как резервный путь, автообновление 60-дневного токена, асинхронный цикл контейнеров `POST /media` → `poll_ig_container` → `media_publish`)
- [x] HTTP-маршруты + OpenAPI 3.1 + TS-схема + фоновый воркер планировщика, немедленной очистки буфера и рефреша токенов (`jobs_worker.rs`), скоупы ИИ-агента `social:read` / `social:write` / `social:draft` (черновики на подтверждение мастера и запланированные публикации), обновление `docs/architecture-map.md` и `.env.example`
- [x] UI раздела «Анонсы»: вкладки «Лента и 14-дневный план» / «Каналы соцсетей», единый редактор поста с галочками площадок, валидацией длины текста, планированием до 14 дней, дублированием и встроенным клиентским `<canvas>`-генератором чередующихся текстовых подложек `1080×1920` («Светлая / Тёмная / Нефрит»)
- [x] Интеграционные тесты PostgreSQL (`smoke.rs`), Playwright E2E + WCAG AA + скриншоты

## Обязательные аудиты перед закрытием

- [x] **Технический аудит (`opencode-go/deepseek-v4.1-flash`):** `PASS` (2027-01-02, CI `53280818361`, 0 P0 / 0 P1)
- [x] **Визуальный аудит (субагент `reviewer` по скриншотам CI):** `PASS` (2027-01-02, 12 скриншотов `390px` и `1280px`, светлая и тёмная темы, 0 P0 / 0 P1)
