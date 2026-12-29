# Карта архитектуры — master-platform (живая документация)

Документ обновляется синхронно с каждым изменением срезов, схемы БД, маршрутов API, событий SSE и переменных окружения.

## 1. Слои Cargo Workspace

| Крейт | Слой | Допустимые зависимости | Текущий статус |
| :--- | :--- | :--- | :--- |
| `crates/domain` | Ядро предметной области | Только `async-trait`, `serde`, `thiserror`, `uuid` | Каркас (`E01`) |
| `crates/application` | Сценарии использования (7 срезов) | Только `domain`, `async-trait`, `thiserror` | Каркас (`E01`) |
| `crates/infrastructure` | Адаптеры (PostgreSQL, S3, OAuth, боты, экспорт, SSE) | `domain`, `sqlx 0.8`, `lettre`, `qrcode`, `rust_xlsxwriter`, `web-push`, `tokio` | Каркас (`E01`) |
| `crates/server` | HTTP (`axum 0.8`), `rust-embed 8` (`web/dist`), воркеры, Composition Root | `domain`, `application`, `infrastructure`, `axum 0.8`, `utoipa 5`, `rust-embed 8`, `tower-http 0.6` | Каркас (`E01`) |

## 2. Вертикальные срезы

| Срез | Зона ответственности | Статус реализации |
| :--- | :--- | :--- |
| `identity` | Единый аккаунт, сессии, VK/Яндекс/Telegram OAuth, Email OTP, 152-ФЗ согласия, API-токены | Запланировано (`E02`, `E08`) |
| `showcase` | Профиль и настройки мастера, витрина `/@slug`, 4 категории позиций, S3 + WebP, OpenGraph | Запланировано (`E03`) |
| `qr` | Размеченные QR-коды, бессрочная метка источника, печатные макеты PNG/SVG/PDF | Запланировано (`E04`) |
| `orders` | Заявки, циклы `item` и `service`, самовывоз и СДЭК/Почта, ручная предоплата/доплата, передача | Запланировано (`E05`) |
| `crm` | Изолированная CRM, склейка офлайн-клиента, бонусный баланс, «Мои мастера», экспорт CSV/XLSX | Запланировано (`E06`) |
| `messaging` | Каналы уведомлений (Email OTP, боты Telegram/ВК/MAX, PWA Push), очередь `jobs`, анонсы | Запланировано (`E07`) |
| `operator` | Жалобы, модерация, удаление/обезличивание ПДн по 152-ФЗ, мониторинг очередей | Запланировано (`E08`) |

## 3. Активные маршруты HTTP (E01)

| Метод и путь | Назначение |
| :--- | :--- |
| `GET /healthz` | Проверка готовности бинарника и подключения к PostgreSQL (`200 OK` или `503` без БД в prod) |
| `GET /metrics` | Базовые метрики сервиса в формате Prometheus |
| `GET /api/v1/openapi.json` | Автогенерируемая спецификация OpenAPI 3.1 (`utoipa 5`) |
| `ANY /api/*` | Единый JSON `404 NOT_FOUND` (`ApiError`) для неизвестных API-маршрутов |
| `GET /manifest.webmanifest`, `/sw.js`, `/icon.svg` | PWA-манифест, Service Worker и иконка, вшитые в бинарник |
| `GET /` | Главная страница-лендинг с серверными OpenGraph-метаданными и самохостингом шрифтов `Geologica` / `Onest` |
| `GET /@:slug` | Публичная витрина мастера с серверной инъекцией OpenGraph (поддержка `noindex` в `inject_meta`, чтение флага `is_indexed` из БД подключается в `E03`) |
| `GET /*` (SPA fallback) | Отдача вшитого Vue 3 SPA из `rust-embed` (маршруты кабинетов `/app/*` добавляются в `E02`–`E08`) |

Защита HTTP-слоя: per-IP rate-limiter с жёстким лимитом памяти (`crates/server/src/http/rate_limit.rs`), лимит тела запроса `15 МБ`, внешние security-заголовки (`X-Content-Type-Options`, `X-Frame-Options`, `Referrer-Policy`, `Permissions-Policy`, `Strict-Transport-Security`, `Content-Security-Policy`).

## 4. Таблицы PostgreSQL, миграции и резервное копирование

- `20261229200000_init_meta.sql` — служебная стартовая миграция `E01` для проверки пайплайна `sqlx::migrate!()` под `pg_advisory_lock`.
- Ежедневное резервное копирование и проверка восстановления (`NFR15`): [deploy/scripts/backup-postgres.sh](../deploy/scripts/backup-postgres.sh) (`03:15 UTC`, хранение 14 дней) и еженедельный restore-drill [deploy/scripts/verify-restore.sh](../deploy/scripts/verify-restore.sh) (`03:45 UTC` по воскресеньям, проверка развёртывания во временную БД и контроль `RTO <= 4 ч`) в [deploy/ansible/deploy.yml](../deploy/ansible/deploy.yml).

## 5. События SSE и очереди `jobs`

- Канал `GET /api/v1/events/stream` и таблица `realtime_events` добавляются в `E05`.
- Таблица `jobs` (`FOR UPDATE SKIP LOCKED`) и воркеры доставки добавляются в `E07`.

## 6. Переменные окружения (`.env.example`)

| Переменная | Назначение | Обязательна |
| :--- | :--- | :--- |
| `APP_BIND_ADDR` | Адрес прослушивания HTTP (`127.0.0.1:8085`) | Нет (`127.0.0.1:8085`) |
| `APP_PUBLIC_URL` | Публичный адрес (`https://мастера.цифровой-кооператив.рф`) | Да |
| `RUST_LOG` | Уровень структурных JSON-логов (`info,master_platform_server=debug`) | Нет |
| `DEV_SANDBOX` | Тестовый режим (`0` в prod, `1` в CI/dev) | Нет (`0`) |
| `DATABASE_URL` | Строка подключения PostgreSQL 17/18 (в prod обязательна, без неё процесс завершается при старте) | Да (в prod/test) |
| `APP_SECRET_KEY` | Секрет подписи сессий и токенов (с `E02`) | Да (с `E02`) |
| `S3_ENDPOINT`, `S3_BUCKET`, `S3_ACCESS_KEY`, `S3_SECRET_KEY`, `S3_PUBLIC_BASE_URL`, `BACKUP_S3_URI` | Конфигурация S3-хранилища фото и выгрузки бэкапов PostgreSQL в РФ | Да (с `E03` / off-site бэкап) |
| `SMTP_HOST`, `SMTP_PORT`, `SMTP_USER`, `SMTP_PASSWORD`, `SMTP_FROM` | Отправка Email OTP и писем уведомлений (с `E02`/`E07`) | Да (в prod с `E02`) |
| `VK_CLIENT_ID`, `VK_CLIENT_SECRET`, `YANDEX_CLIENT_ID`, `YANDEX_CLIENT_SECRET` | OAuth2-приложения ВКонтакте ID и Яндекс ID (с `E02`) | Нет (опционально) |
| `TELEGRAM_BOT_TOKEN`, `MAX_BOT_TOKEN` | Токены ботов мессенджеров (с `E07`) | Нет (опционально) |
| `VAPID_PUBLIC_KEY`, `VAPID_PRIVATE_KEY` | Ключи Web Push PWA (с `E07`) | Нет (опционально) |
