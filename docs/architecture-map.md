# Карта архитектуры — master-platform (живая документация)

Документ обновляется синхронно с каждым изменением срезов, схемы БД, маршрутов API, событий SSE и переменных окружения.

## 1. Слои Cargo Workspace

| Крейт | Слой | Допустимые зависимости | Текущий статус |
| :--- | :--- | :--- | :--- |
| `crates/domain` | Ядро предметной области | Только `async-trait`, `chrono`, `serde`, `thiserror`, `uuid` | `E01–E09 (v0.1.0)` |
| `crates/application` | Сценарии использования (7 срезов) | Только `domain`, `async-trait`, `chrono`, `thiserror`, `uuid` | `E01–E09 (v0.1.0)` |
| `crates/infrastructure` | Адаптеры (PostgreSQL, S3, WebP/JPEG, QR, OAuth, SMTP, боты, экспорт, SSE) | `domain`, `sqlx 0.8`, `image 0.25`, `qrcode 0.14`, `csv`, `rust_xlsxwriter`, `reqwest`, `ring`, `lettre`, `sha2`, `hmac`, `rand`, `base64`, `hex`, `tokio`, `chrono`, `serde`, `serde_json`, `uuid` | `E01–E09 (v0.1.0)` |
| `crates/server` | HTTP (`axum 0.8`), `rust-embed 8` (`web/dist`), воркеры, Composition Root | `domain`, `application`, `infrastructure`, `axum 0.8` (`multipart`), `axum-extra`, `utoipa 5`, `rust-embed 8`, `tokio-stream`, `tower-http 0.6`, `chrono`, `uuid` | `E01–E09 (v0.1.0)` |

## 2. Вертикальные срезы

| Срез | Зона ответственности | Статус реализации |
| :--- | :--- | :--- |
| `identity` | Единый аккаунт, сессии, VK/Яндекс/Telegram OAuth, Email OTP, 152-ФЗ согласия, API-токены | Реализовано (`E02`, `E08`) |
| `showcase` | Профиль и настройки мастера, витрина `/@slug`, 4 категории позиций, загрузка и сжатие фото (S3 SigV4 / PostgreSQL `media_assets`), серверный OpenGraph и `noindex` | Реализовано (`E03`) |
| `qr` | Размеченные QR-коды, бессрочная метка источника (`mp_qr_src`), печатные макеты SVG/PNG/PDF (`qrcode` EcLevel Q) | Реализовано (`E04`) |
| `orders` | Заявки, циклы `item` и `service`, самовывоз и СДЭК/Почта, ручная предоплата/доплата, передача, SSE | Реализовано (`E05`) |
| `crm` | Изолированная CRM, склейка офлайн-клиента, бонусный баланс, «Мои мастера», экспорт CSV/XLSX | Реализовано (`E06`) |
| `messaging` | Каналы уведомлений (Email OTP, боты Telegram/ВК/MAX, PWA Push), очередь `jobs` и клиентские анонсы | Реализовано (`E07`) |
| `social` | Мультиканальные анонсы, контент-календарь (до 14 дней), приватный буфер Cloudflare R2 (загрузка через сервер, доставка по временным Presigned GET URL, немедленная очистка) и кросспостинг (Telegram-канал, Telegram Stories, сообщество ВК, Instagram Post/Story/Reels) | Реализовано (`E10`, [ADR 0002](decisions/0002-private-r2-social-media-buffer.md)) |
| `operator` | Жалобы, модерация витрин и рассылок, транзакционное удаление/обезличивание ПДн по 152-ФЗ, мониторинг очередей и аудит API-токенов | Реализовано (`E08`) |

## 3. Активные маршруты HTTP (`E01–E10`)

| Метод и путь | Назначение |
| :--- | :--- |
| `GET /healthz` | Проверка готовности бинарника и подключения к PostgreSQL (`200 OK` или `503`) |
| `GET /metrics` | Базовые метрики сервиса в формате Prometheus (закрыт в Nginx на `127.0.0.1`) |
| `GET /api/v1/openapi.json` | Автогенерируемая спецификация OpenAPI 3.1 (`utoipa 5`) |
| `POST /api/v1/auth/email/request-otp` | Запрос 6-значного кода на email (атомарный лимит 5 OTP / 10 мин под `pg_advisory_xact_lock`) |
| `POST /api/v1/auth/email/verify-otp` | Вход/регистрация по коду с фиксацией согласий 152-ФЗ и установкой `HttpOnly` cookie `mp_session` |
| `POST /api/v1/auth/email/confirm` | Подтверждение или смена email для авторизованного пользователя (`AuthUser`, только сессия) |
| `POST /api/v1/auth/telegram` | Вход через Telegram Login Widget с проверкой HMAC-SHA256 |
| `GET /api/v1/auth/oauth/{provider}/start` | Подписанный HMAC `state` с nonce-cookie `mp_oauth_nonce` и ссылка авторизации VK ID / Яндекс ID |
| `GET /api/v1/auth/oauth/{provider}/callback` | Проверка nonce-cookie, обмен OAuth `code`, атомарная регистрация/вход и редирект в `/app` |
| `POST /api/v1/auth/sandbox-login` | Тестовый вход (активен строго при `DEV_SANDBOX=1`, иначе `404`) |
| `GET /api/v1/auth/me` | Текущий профиль и журнал согласий 152-ФЗ (`AuthUser`, scope `account:read`) |
| `POST /api/v1/auth/logout` | Отзыв сессии в PostgreSQL и очистка cookie `mp_session` |
| `POST /api/v1/auth/consents` | Запись или отзыв согласия 152-ФЗ / анонсов в `consent_audit_log` |
| `GET /api/v1/master/profile` | Получение профиля витрины текущего пользователя (`AuthUser`, scope `showcase:read`) |
| `PUT /api/v1/master/profile` | Создание или обновление профиля мастера, реквизитов, самовывоза, СДЭК/Почты, бонусов и индексации (`AuthUser`, scope `showcase:write`) |
| `GET /api/v1/master/catalog-items` | Список позиций витрины текущего мастера (`MasterScope`, `WHERE master_id = $1`) |
| `POST /api/v1/master/catalog-items` | Создание позиции витрины в одной из 4 категорий с правилом предоплаты (`MasterScope`) |
| `PUT /api/v1/master/catalog-items/{id}` | Обновление своей позиции витрины (`MasterScope`, `403` на чужой `master_id`) |
| `DELETE /api/v1/master/catalog-items/{id}` | Удаление своей позиции витрины (`MasterScope`, `403` на чужой `master_id`) |
| `POST /api/v1/master/media` | Загрузка фото (`multipart/form-data`), сжатие в `spawn_blocking` (≤ 300 КБ), сохранение в S3 РФ или `media_assets` (`MasterScope`) |
| `GET /api/v1/media/{id}` | Отдача сжатого медиафайла из `media_assets` с `Cache-Control: immutable` и `nosniff` |
| `GET /api/v1/public/masters/{slug}` | Анонимное чтение опубликованной витрины и активных позиций (без 152-ФЗ окна) |
| `GET /api/v1/master/qr-codes` | Список размеченных QR-кодов текущего мастера (`MasterScope`, `WHERE master_id = $1`) |
| `POST /api/v1/master/qr-codes` | Выпуск размеченного QR-кода с приветственными баллами и опцией закрепления (`MasterScope`) |
| `POST /api/v1/master/qr-codes/{id}/pin` | Атомарное закрепление активного QR-кода (`MasterScope`, `403` на чужой `master_id`) |
| `DELETE /api/v1/master/qr-codes/{id}` | Удаление своего QR-кода (`MasterScope`, `403` на чужой `master_id`) |
| `GET /api/v1/master/qr-codes/{id}/download` | Скачивание макета QR (`format=svg|png|pdf`, коррекция Q, `MasterScope`, `403` на чужой QR) |
| `GET /q/{code}` | Публичный переход по QR: атомарный инкремент `scans_count`, установка бессрочной cookie `mp_qr_src`, редирект `307` на `/@{slug}?qr_src={code}` |
| `POST /api/v1/client/orders` | Создание заявки клиентом с `Idempotency-Key`, фото-референсами (FR21), уникальной копеечной подсказкой (FR23), самовывозом или СДЭК/Почтой (`AuthUser`, только сессия) |
| `POST /api/v1/client/orders/media/{master_slug}` | Загрузка фото-референса или чека оплаты клиентом со сжатием `≤ 300 КБ` (`AuthUser`, только сессия) |
| `GET /api/v1/client/orders` | Cursor-список заказов клиента с реквизитами прямой оплаты, QR-оплатой и трек-номерами (`AuthUser`, `WHERE client_user_id = $1`) |
| `POST /api/v1/client/orders/{id}/mark-paid` | Отметка клиента «Я оплатил» с опциональным чеком (FR26) и SSE-событием мастеру (`AuthUser`, `403` на чужой заказ) |
| `POST /api/v1/client/orders/{id}/cancel` | Отмена активной заявки клиентом (`AuthUser`, `403` на чужой заказ) |
| `GET /api/v1/master/orders` | Cursor-список заказов мастера с фильтром по статусу (`MasterScope`, `WHERE master_id = $1`, scope `orders:read`) |
| `POST /api/v1/master/orders/{id}/confirm-payment` | Ручное подтверждение предоплаты / полной оплаты / доплаты остатка через методы `Order` (`MasterScope`, `403` на чужой заказ) |
| `POST /api/v1/master/orders/{id}/start-work` | Взятие изделия в работу (`in_progress`) или подтверждение услуги (`confirmed`) (`MasterScope`) |
| `POST /api/v1/master/orders/{id}/handover` | «Готов — оповестить клиента» (самовывоз или обязательный трек-номер СДЭК/Почты) (`MasterScope`) |
| `POST /api/v1/master/orders/{id}/complete` | Завершение заказа (`Выдан` / `Проведён`) (`MasterScope`) |
| `POST /api/v1/master/orders/{id}/cancel` | Отмена заказа мастером (`MasterScope`, `403` на чужой заказ) |
| `GET /api/v1/master/clients` | Cursor-список клиентов мастера с поиском и фильтром по QR (`MasterScope`, `WHERE master_id = $1`, scope `crm:read`) |
| `POST /api/v1/master/clients` | Ручное добавление клиента с автосклейкой по подтверждённой почте (`MasterScope`, scope `crm:write`) |
| `PATCH /api/v1/master/clients/{id}` | Обновление имени, телефона и заметок клиента (`MasterScope`, `403` на чужого клиента) |
| `GET /api/v1/master/clients/{id}/bonuses` | Cursor-история операций `bonus_ledger` клиента (`MasterScope`, `403` на чужого клиента) |
| `POST /api/v1/master/clients/{id}/bonuses` | Транзакционное начисление/списание бонусных баллов мастера с `Idempotency-Key` (`MasterScope`, `403` на чужого клиента) |
| `GET /api/v1/master/clients/export` | Выгрузка базы клиентов мастера в CSV (UTF-8 BOM, защита от formula injection) или `.xlsx` (`rust_xlsxwriter`) (`MasterScope`) |
| `GET /api/v1/client/masters` | Личный список «Мои мастера» клиента с локальными бонусными балансами без общего каталога (`AuthUser`, только сессия) |
| `GET /api/v1/notifications/channels` | Состояние 5 каналов уведомлений (Email, Telegram, ВКонтакте, MAX, PWA Push) и VAPID public key (`AuthUser`, только сессия) |
| `POST /api/v1/notifications/channels/{channel}/start-bind` | Генерация 15-минутного одноразового токена и deep-link для подключения бота Telegram / ВКонтакте / MAX (`AuthUser`, только сессия) |
| `POST /api/v1/notifications/channels/{channel}/toggle` | Включение/выключение подключённого канала (Email требует подтверждённой почты) (`AuthUser`, только сессия) |
| `POST /api/v1/notifications/channels/web-push` | Сохранение подписки браузера Web Push (endpoint, p256dh, auth) (`AuthUser`, только сессия) |
| `POST /api/v1/webhooks/telegram`, `/vk`, `/max` | Вебхуки ботов с constant-time проверкой секрета для подтверждения deep-link привязки |
| `GET /api/v1/master/announcements` | Cursor-список анонсов мастера (`MasterScope`, `WHERE master_id = $1`) |
| `POST /api/v1/master/announcements` | Отправка анонса с сегментацией по QR и outbox-задачами в `jobs` (`MasterScope`, только сессия) |
| `GET/POST /api/v1/master/social-accounts`, `GET .../instagram/oauth-start`, `GET .../instagram/oauth-callback`, `DELETE /api/v1/master/social-accounts/{id}` | Подключение, Instagram Business OAuth, список и отзыв каналов соцсетей мастера (Telegram-канал, Telegram Stories, ВК-сообщество, Instagram; токены шифруются AES-256-GCM) |
| `POST /api/v1/master/social-media/presign`, `PUT .../{id}/upload`, `GET .../{id}/preview`, `POST .../{id}/confirm` | Загрузка фото (≤ 10 МБ) и видео (≤ 50 МБ) во временное хранилище Cloudflare R2 (приватный бакет, предпросмотр через авторизованный `/preview`, доставка в соцсети по временным SigV4 Presigned GET URL и немедленная очистка через outbox `purge_social_media`) |
| `GET/POST /api/v1/master/social-posts`, `PATCH/DELETE .../{id}`, `POST .../{id}/duplicate`, `POST .../{id}/retry` | Контент-календарь (до 14 дней), черновики ИИ-агента (`social:draft`/`social:write`), мультиканальный кросспостинг, перенос, дублирование и повтор |
| `GET /api/v1/client/announcements` | Cursor-лента анонсов от мастеров клиента с учётом согласия 152-ФЗ и отписок (`AuthUser`, только сессия) |
| `POST /api/v1/client/masters/{master_id}/unsubscribe`, `/resubscribe` | Отписка и возобновление подписки на анонсы конкретного мастера (`AuthUser`, только сессия) |
| `GET/POST /unsubscribe/{token}` | Подписанный маршрут отписки от анонсов мастера: `GET` — страница подтверждения (защита от почтовых сканеров), `POST` — RFC 8058 One-Click отписка |
| `POST /api/v1/client/reports` | Отправка жалобы на спам/нарушение оператору платформы (`AuthUser`, только сессия) |
| `POST /api/v1/auth/delete-account` | Самостоятельное транзакционное удаление и обезличивание ПДн по 152-ФЗ РФ (`AuthUser`, только сессия) |
| `GET/POST /api/v1/master/api-tokens`, `DELETE /api/v1/master/api-tokens/{id}` | Выпуск (`mp_live_...`, показ 1 раз, SHA-256 в БД), список и отзыв scoped Bearer-токенов ИИ-агента (`MasterScope`, только сессия) |
| `GET /api/v1/admin/reports`, `POST /api/v1/admin/reports/{id}/resolve` | Cursor-список и разбор жалоб с опциональной блокировкой витрины или рассылок (`OperatorScope`) |
| `POST /api/v1/admin/masters/{id}/moderate` | Ограничение витрины или рассылок мастера с фиксацией в `api_audit_log` (`OperatorScope`) |
| `POST /api/v1/admin/users/{id}/anonymize` | Транзакционное удаление и обезличивание ПДн пользователя по 152-ФЗ (`<= 60 сек`) с сохранением финансовой статистики заказов (`OperatorScope`) |
| `GET /api/v1/admin/jobs`, `GET /api/v1/admin/audit-log` | Состояние очереди `jobs` и cursor-журнал аудита `api_audit_log` без ПДн (`OperatorScope`) |
| `GET /api/v1/events/stream` | Живой поток SSE (`axum::response::Sse`, heartbeat 20 сек, `Last-Event-ID` за 24 ч, `X-Accel-Buffering: no`, без сжатия) |
| `ANY /api/*` | Единый JSON `404 NOT_FOUND` (`ApiError`) для неизвестных API-маршрутов |
| `GET /manifest.webmanifest`, `/sw.js`, `/icon.svg` | PWA-манифест, Service Worker и иконка, вшитые в бинарник |
| `GET /`, `/login` (→ `/`), `/@:slug`, `/app/*` | Вшитое Vue 3 SPA: на `/` страница входа, на `/@:slug` серверный OpenGraph, `noindex` и `<script id="mp-initial-state" type="application/json">` |

Защита HTTP-слоя: 3-бакетный per-IP rate-limiter по доверенному `X-Real-IP` от Nginx (`auth` 10/мин в prod / 60/мин в `DEV_SANDBOX=1`; `api` 180/мин; `public/healthz` 600/мин; статика без лимита), экстракторы `AuthUser` (с проверкой scopes API-токенов), `MasterScope` (`WHERE master_id = $1`, `403` на чужие данные) и `OperatorScope`, привязка OAuth `state` через `HttpOnly` cookie `mp_oauth_nonce`, лимит тела `15 МБ` (и `55 МБ` на fallback-загрузку видео кросспостинга `PUT /api/v1/master/social-media/{id}/upload`), внешние security-заголовки (`CSP script-src 'self'`, динамический `connect-src`/`media-src` для заданного `SOCIAL_S3_*`, `HSTS`, `X-Frame-Options`, `X-Content-Type-Options`, `Referrer-Policy`, `Permissions-Policy`), логирование пути без query-параметров и без текста ошибок БД (152-ФЗ).

## 4. Таблицы PostgreSQL, миграции и резервное копирование

- `20261229200000_init_meta.sql` — служебная таблица `platform_meta`.
- `20261229210500_identity.sql` — таблицы `users`, `auth_identities`, `sessions`, `email_otps`, `consent_audit_log`, `api_tokens`.
- `20261229211500_consent_entry_point.sql` — поле `entry_point` в `consent_audit_log` (FR4) и индекс окна rate-limit `idx_email_otps_rate_window`.
- `20261229220000_showcase.sql` — таблицы `masters`, `catalog_items` (цены строго в `price_kopeks BIGINT`), `media_assets`.
- `20261229223000_qr_codes.sql` — таблица `qr_codes` с частичным уникальным индексом `uq_qr_codes_single_pinned` на один закреплённый QR у мастера.
- `20261229230000_orders_realtime.sql` — таблицы `orders` (раздельные машины состояний `item`/`service`, `uq_orders_client_idempotency`, cursor-индексы) и `realtime_events` (буфер SSE `Last-Event-ID` на 24 ч).
- `20261229231000_orders_attachments.sql` — поля `reference_photos` (FR21), `payment_receipt_url` (FR26) и БД-инварианты `paid_kopeks <= total_kopeks`, `prepay_kopeks <= total_kopeks`.
- `20261229233000_crm_bonuses.sql` — таблицы `master_clients` (изоляция `master_id`, склейка офлайн-клиентов, бессрочный `source_qr_id`/`source_label`) и `bonus_ledger` (журнал с `idempotency_key UNIQUE`).
- `20261229235000_messaging_jobs.sql` — таблицы `notification_channels`, `channel_bind_tokens`, `client_unsubscribes`, `announcements`, `announcement_deliveries` и `jobs` (очередь доставки `FOR UPDATE SKIP LOCKED` с `dedup_key UNIQUE`).
- `20261230001000_operator_api.sql` — поле `masters.is_broadcasts_blocked`, таблицы `abuse_reports` и журнал аудита `api_audit_log` (без ПДн, с cursor-индексами).
- `20261230002000_audit_immutability.sql` — триггер `trg_api_audit_log_append_only`, гарантирующий неизменяемость `api_audit_log` на уровне PostgreSQL.
- `20261230003000_jobs_purge_and_audit_fk.sql` — тип задачи `purge_media` в `jobs` для транзакционного outbox-удаления S3-медиа по 152-ФЗ и снятие `ON DELETE SET NULL` FK с append-only `api_audit_log`.
- `20270102090000_social_crossposting.sql` — нормализованные аддитивные таблицы `social_accounts`, `social_media_assets`, `social_posts`, `social_post_targets` (без изменения `announcements`) и расширение `jobs.job_type` для кросспостинга (`publish_social_post`, `poll_ig_container`, `refresh_social_token`, `purge_social_media`). Воркер выполняет `publish_social_post`, `poll_ig_container` и durable outbox-удаление `purge_social_media` (ставящееся в `jobs` в одной транзакции с финализацией/отменой поста и TTL), а обновление истекающих токенов — через `FOR UPDATE SKIP LOCKED` с 10-минутным backoff.
- Ежедневное резервное копирование и проверка восстановления (`NFR15`): [deploy/scripts/backup-postgres.sh](../deploy/scripts/backup-postgres.sh) (`03:15 UTC`, хранение 14 дней) и еженедельный restore-drill [deploy/scripts/verify-restore.sh](../deploy/scripts/verify-restore.sh) (`03:45 UTC` по воскресеньям, контроль `RTO <= 4 ч`).

## 5. События SSE и очереди `jobs`

- Канал `GET /api/v1/events/stream` (`PgRealtimeEventBus`: `tokio::sync::broadcast` + буфер `realtime_events` на 24 ч с периодической очисткой раз в час). События без ПДн: `order.created`, `order.payment_marked`, `order.payment_confirmed`, `order.in_progress`, `order.handover_notified`, `order.completed`, `order.cancelled`, `bonus.updated`, `announcement.published`.
- Фоновый воркер `crates/server/src/workers/jobs_worker.rs` забирает пакеты из `jobs` через `FOR UPDATE SKIP LOCKED`, повторно проверяет актуальное согласие 152-ФЗ, отписку и статус блокировки рассылок мастера (`is_blocked OR is_broadcasts_blocked`) перед доставкой, выполняет отправку `deliver_announcement` через `MultiChannelDispatcher` (Email SMTP с заголовками RFC 8058 `List-Unsubscribe` / `List-Unsubscribe-Post`, боты Telegram / ВКонтакте / MAX с проверкой ошибок JSON API, PWA Web Push по RFC 8030/8292 с ES256 VAPID-подписью через `ring` и обработчиком `push` в `sw.js`), гарантированное outbox-удаление S3-медиа по 152-ФЗ (`purge_media`), а также кросспостинг E10 (`publish_social_post`, асинхронный опрос `poll_ig_container`, durable outbox-очистка временного буфера `purge_social_media` и защищённый `FOR UPDATE SKIP LOCKED` рефреш токенов с 10-минутным backoff) с возвратом зависших задач, экспоненциальным backoff и мягким завершением по сигналу `watch`.

## 6. Переменные окружения (`.env.example`)

| Переменная | Назначение | Обязательна |
| :--- | :--- | :--- |
| `APP_BIND_ADDR` | Адрес прослушивания HTTP (`127.0.0.1:8085`) | Нет (`127.0.0.1:8085`) |
| `APP_PUBLIC_URL` | Публичный адрес (`https://мастера.цифровой-кооператив.рф`) | Да |
| `RUST_LOG` | Уровень структурных JSON-логов (`info,master_platform_server=info`) | Нет |
| `DEV_SANDBOX` | Тестовый режим (`0` в prod, `1` в CI/dev) | Нет (`0`) |
| `DATABASE_URL` | Строка подключения PostgreSQL 17/18 (в prod обязательна) | Да (в prod/test) |
| `APP_SECRET_KEY` | Секрет подписи сессий, OTP и OAuth state (≥ 32 символов, не плейсхолдер; в prod обязателен) | Да |
| `S3_ENDPOINT`, `S3_BUCKET`, `S3_ACCESS_KEY`, `S3_SECRET_KEY`, `S3_PUBLIC_BASE_URL`, `BACKUP_S3_URI` | S3-хранилище фото в РФ (SigV4; при отсутствии — fallback в PostgreSQL `media_assets`) и off-site бэкапы | Нет (рекомендуется в prod) |
| `SOCIAL_S3_ENDPOINT`, `SOCIAL_S3_BUCKET`, `SOCIAL_S3_REGION`, `SOCIAL_S3_ACCESS_KEY`, `SOCIAL_S3_SECRET_KEY`, `SOCIAL_S3_PUBLIC_BASE_URL` | Приватный зарубежный S3-буфер (Cloudflare R2, `region=auto`, TTL ≤ 15 дней поверх 14-дневного горизонта) с немедленной очисткой после публикации; `SOCIAL_S3_PUBLIC_BASE_URL` опционален (без него используются временные SigV4 Presigned GET URL) | Нет (требуется для Instagram) |
| `INSTAGRAM_CLIENT_ID`, `INSTAGRAM_CLIENT_SECRET` | Приложение Instagram Business OAuth для подключения аккаунта мастером в 1 клик (обмен на 60-дневный токен + автообновление) | Нет (опционально) |
| `SMTP_HOST`, `SMTP_PORT`, `SMTP_USER`, `SMTP_PASSWORD`, `SMTP_FROM` | Отправка Email OTP и писем уведомлений | Да (в prod с `E02`) |
| `VK_CLIENT_ID`, `VK_CLIENT_SECRET`, `YANDEX_CLIENT_ID`, `YANDEX_CLIENT_SECRET` | OAuth2-приложения ВКонтакте ID и Яндекс ID | Нет (опционально) |
| `VK_BOT_TOKEN`, `VK_GROUP_HANDLE`, `VK_WEBHOOK_SECRET` | Бот ВКонтакте, handle сообщества и секрет вебхука | Нет (опционально) |
| `TELEGRAM_BOT_TOKEN`, `TELEGRAM_BOT_USERNAME`, `TELEGRAM_WEBHOOK_SECRET` | Токен, имя бота Telegram и секрет вебхука | Нет (опционально) |
| `MAX_BOT_TOKEN`, `MAX_BOT_HANDLE`, `MAX_WEBHOOK_SECRET` | Токен, handle бота MAX и секрет вебхука | Нет (опционально) |
| `VAPID_PUBLIC_KEY`, `VAPID_PRIVATE_KEY` | Ключи Web Push PWA | Нет (опционально) |
