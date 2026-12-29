# Карта архитектуры — master-platform (живая документация)

Документ обновляется синхронно с каждым изменением срезов, схемы БД, маршрутов API, событий SSE и переменных окружения.

## 1. Слои Cargo Workspace

| Крейт | Слой | Допустимые зависимости | Текущий статус |
| :--- | :--- | :--- | :--- |
| `crates/domain` | Ядро предметной области | Только `async-trait`, `chrono`, `serde`, `thiserror`, `uuid` | `E01–E02` |
| `crates/application` | Сценарии использования (7 срезов) | Только `domain`, `async-trait`, `chrono`, `thiserror`, `uuid` | `E01–E02` |
| `crates/infrastructure` | Адаптеры (PostgreSQL, S3, OAuth, SMTP, боты, экспорт, SSE) | `domain`, `sqlx 0.8`, `reqwest`, `lettre`, `sha2`, `hmac`, `rand`, `base64`, `hex` | `E01–E02` |
| `crates/server` | HTTP (`axum 0.8`), `rust-embed 8` (`web/dist`), воркеры, Composition Root | `domain`, `application`, `infrastructure`, `axum 0.8`, `axum-extra`, `utoipa 5`, `rust-embed 8`, `tower-http 0.6` | `E01–E02` |

## 2. Вертикальные срезы

| Срез | Зона ответственности | Статус реализации |
| :--- | :--- | :--- |
| `identity` | Единый аккаунт, сессии, VK/Яндекс/Telegram OAuth, Email OTP, 152-ФЗ согласия, API-токены | Реализовано (`E02`); управление API-токенами — `E08` |
| `showcase` | Профиль и настройки мастера, витрина `/@slug`, 4 категории позиций, S3 + WebP, OpenGraph | Запланировано (`E03`) |
| `qr` | Размеченные QR-коды, бессрочная метка источника, печатные макеты PNG/SVG/PDF | Запланировано (`E04`) |
| `orders` | Заявки, циклы `item` и `service`, самовывоз и СДЭК/Почта, ручная предоплата/доплата, передача | Запланировано (`E05`) |
| `crm` | Изолированная CRM, склейка офлайн-клиента, бонусный баланс, «Мои мастера», экспорт CSV/XLSX | Запланировано (`E06`) |
| `messaging` | Каналы уведомлений (Email OTP, боты Telegram/ВК/MAX, PWA Push), очередь `jobs`, анонсы | Запланировано (`E07`) |
| `operator` | Жалобы, модерация, удаление/обезличивание ПДн по 152-ФЗ, мониторинг очередей | Запланировано (`E08`) |

## 3. Активные маршруты HTTP (`E01–E02`)

| Метод и путь | Назначение |
| :--- | :--- |
| `GET /healthz` | Проверка готовности бинарника и подключения к PostgreSQL (`200 OK` или `503`) |
| `GET /metrics` | Базовые метрики сервиса в формате Prometheus (закрыт в Nginx на `127.0.0.1`) |
| `GET /api/v1/openapi.json` | Автогенерируемая спецификация OpenAPI 3.1 (`utoipa 5`) |
| `POST /api/v1/auth/email/request-otp` | Запрос 6-значного одноразового кода на email (`login` / `verify_email`, строгий rate-limit) |
| `POST /api/v1/auth/email/verify-otp` | Вход/регистрация по коду с фиксацией согласий 152-ФЗ и установкой `HttpOnly` cookie `mp_session` |
| `POST /api/v1/auth/email/confirm` | Подтверждение или смена email для авторизованного пользователя (`AuthUser`) |
| `POST /api/v1/auth/telegram` | Вход через Telegram Login Widget с проверкой HMAC-SHA256 |
| `GET /api/v1/auth/oauth/{provider}/start` | Подписанный HMAC `state` (с `qr_src` и флагами 152-ФЗ) и ссылка авторизации VK ID / Яндекс ID |
| `GET /api/v1/auth/oauth/{provider}/callback` | Обмен OAuth `code` на профиль VK ID / Яндекс ID, атомарная регистрация/вход и редирект в `/app` |
| `POST /api/v1/auth/sandbox-login` | Тестовый вход (активен строго при `DEV_SANDBOX=1`, иначе `404`) |
| `GET /api/v1/auth/me` | Текущий профиль и журнал согласий 152-ФЗ (`AuthUser`) |
| `POST /api/v1/auth/logout` | Отзыв сессии в PostgreSQL и очистка cookie `mp_session` |
| `POST /api/v1/auth/consents` | Запись или отзыв согласия 152-ФЗ / анонсов в `consent_audit_log` |
| `ANY /api/*` | Единый JSON `404 NOT_FOUND` (`ApiError`) для неизвестных API-маршрутов |
| `GET /manifest.webmanifest`, `/sw.js`, `/icon.svg` | PWA-манифест, Service Worker и иконка, вшитые в бинарник |
| `GET /`, `/login`, `/app`, `/@:slug` | Вшитое Vue 3 SPA с серверными OpenGraph-метаданными |

Защита HTTP-слоя: 3-бакетный per-IP rate-limiter (`auth` 10/мин в prod / 60/мин в `DEV_SANDBOX=1` для email OTP, Telegram, OAuth start/callback и sandbox-login; `api` 180/мин; `public/healthz` 600/мин; статика без лимита), экстракторы `AuthUser` (с проверкой scopes API-токенов), `MasterScope` (`WHERE master_id = $1`) и `OperatorScope`, одноразовая привязка OAuth `state` через `HttpOnly` cookie `mp_oauth_nonce`, лимит тела `15 МБ`, внешние security-заголовки (`CSP`, `HSTS`, `X-Frame-Options`, `X-Content-Type-Options`, `Referrer-Policy`, `Permissions-Policy`), логирование пути без query-параметров и без текста ошибок БД (152-ФЗ).

## 4. Таблицы PostgreSQL, миграции и резервное копирование

- `20261229200000_init_meta.sql` — служебная таблица `platform_meta`.
- `20261229210500_identity.sql` — таблицы `users`, `auth_identities`, `sessions`, `email_otps`, `consent_audit_log`, `api_tokens`.
- `20261229211500_consent_entry_point.sql` — поле `entry_point` в `consent_audit_log` (FR4) и индекс окна rate-limit `idx_email_otps_rate_window`.
- Ежедневное резервное копирование и проверка восстановления (`NFR15`): [deploy/scripts/backup-postgres.sh](../deploy/scripts/backup-postgres.sh) (`03:15 UTC`, хранение 14 дней) и еженедельный restore-drill [deploy/scripts/verify-restore.sh](../deploy/scripts/verify-restore.sh) (`03:45 UTC` по воскресеньям, контроль `RTO <= 4 ч`).

## 5. События SSE и очереди `jobs`

- Канал `GET /api/v1/events/stream` и таблица `realtime_events` добавляются в `E05`.
- Таблица `jobs` (`FOR UPDATE SKIP LOCKED`) и воркеры доставки добавляются в `E07`.

## 6. Переменные окружения (`.env.example`)

| Переменная | Назначение | Обязательна |
| :--- | :--- | :--- |
| `APP_BIND_ADDR` | Адрес прослушивания HTTP (`127.0.0.1:8085`) | Нет (`127.0.0.1:8085`) |
| `APP_PUBLIC_URL` | Публичный адрес (`https://мастера.цифровой-кооператив.рф`) | Да |
| `RUST_LOG` | Уровень структурных JSON-логов (`info,master_platform_server=info`) | Нет |
| `DEV_SANDBOX` | Тестовый режим (`0` в prod, `1` в CI/dev) | Нет (`0`) |
| `DATABASE_URL` | Строка подключения PostgreSQL 17/18 (в prod обязательна) | Да (в prod/test) |
| `APP_SECRET_KEY` | Секрет подписи сессий, OTP и OAuth state (в prod обязателен) | Да |
| `S3_ENDPOINT`, `S3_BUCKET`, `S3_ACCESS_KEY`, `S3_SECRET_KEY`, `S3_PUBLIC_BASE_URL`, `BACKUP_S3_URI` | Конфигурация S3-хранилища фото и off-site бэкапов PostgreSQL в РФ | Да (с `E03`) |
| `SMTP_HOST`, `SMTP_PORT`, `SMTP_USER`, `SMTP_PASSWORD`, `SMTP_FROM` | Отправка Email OTP и писем уведомлений | Да (в prod с `E02`) |
| `VK_CLIENT_ID`, `VK_CLIENT_SECRET`, `YANDEX_CLIENT_ID`, `YANDEX_CLIENT_SECRET` | OAuth2-приложения ВКонтакте ID и Яндекс ID | Нет (опционально) |
| `TELEGRAM_BOT_TOKEN`, `MAX_BOT_TOKEN` | Токены ботов мессенджеров и Telegram Login | Нет (опционально) |
| `VAPID_PUBLIC_KEY`, `VAPID_PRIVATE_KEY` | Ключи Web Push PWA | Нет (опционально) |
