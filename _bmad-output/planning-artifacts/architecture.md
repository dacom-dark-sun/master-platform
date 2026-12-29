---
stepsCompleted: [1, 2, 3, 4, 5, 6, 7, 8]
lastStep: 8
status: complete
completedAt: '2026-12-29'
inputDocuments:
  - _bmad-output/planning-artifacts/prd.md
  - _bmad-output/planning-artifacts/prd-validation-report.md
  - docs/research-master-platforms.md
  - PRODUCT.md
  - DESIGN.md
  - .impeccable/surfaces/cabinets.md
workflowType: 'architecture'
project_name: 'master-platform'
user_name: 'ant'
date: '2026-12-29'
---

# Architecture Decision Document — master-platform

_Документ формируется пошагово в ходе совместного проектирования. Разделы добавляются последовательно после утверждения каждого блока решений._

## Project Context Analysis

### Requirements Overview

**Functional Requirements (53 требования, FR1–FR53, 7 доменов):**
1. **Главная страница и единый аккаунт (`FR1–FR7`):** лендинг `/` для мастеров; единый аккаунт для ролей мастера и клиента; вход в 1 шаг через ВКонтакте ID, Яндекс ID, Telegram или email OTP; подтверждение email одноразовым кодом (OTP) при регистрации и при включении email-уведомлений; выборочное согласие 152-ФЗ строго в точках сбора ПДн; запрос удаления ПДн.
2. **Личная мультиформатная витрина (`FR8–FR15`):** единая страница `domain/@slug` с 4 категориями позиций (в наличии, на заказ, услуги/практики, обучение), до 10 фото, индивидуальной предоплатой (нет / частичная / 100 %), OpenGraph-превью, тумблером поисковой индексации и анонимным просмотром без регистрации.
3. **Размеченные QR-коды (`FR16–FR20`):** неограниченный выпуск QR с меткой события и печатными макетами (PNG/SVG/PDF); сохранение метки в браузере до входа без искусственного срока сброса; бессрочное закрепление источника в карточке клиента в CRM; статистика переходов, клиентов и заказов.
4. **Заявки, заказы и прямая оплата (`FR21–FR29`):** структурированная заявка с фото-референсами, настраиваемым самовывозом (адрес, график и контакт) или доставкой (СДЭК / Почта России, оплата доставки клиентом при получении без ввода габаритов); раздельные жизненные циклы для физических изделий (`Заявка → Оплата → В работе → Передача → Выполнен` с адресом самовывоза или трек-номером) и услуг/обучения (`Заявка → Подтверждён → Проведён`); гибкие реквизиты прямой оплаты, опциональные копейки, отдельное ручное подтверждение предоплаты и доплаты остатка; живое обновление экранов без перезагрузки.
5. **Изолированная CRM и свободный экспорт (`FR30–FR36`):** автосбор и ручной ввод клиентов/сделок со склейкой при первом входе клиента; заметки, поиск и фильтры; полная выгрузка в CSV (UTF-8 BOM) и `.xlsx` в 1 клик без ограничений; жёсткая изоляция данных между мастерами.
6. **Бонусный баланс и кабинет «Мои мастера» (`FR37–FR42`):** локальный бонусный баланс конкретного мастера (отключаемый в настройках), приветственные баллы по QR, процент с подтверждённой покупки и списание скидкой; кабинет клиента «Мои мастера» без общего каталога чужих мастеров.
7. **Анонсы, каналы уведомлений, оператор и API (`FR43–FR53`):** рассылки по базе и сегментам с антиспам-лимитами (1–2/нед) и отпиской в 1 клик; явное подключение каждого канала (боты Telegram, ВКонтакте и MAX по персональной ссылке, OTP для Email, разрешение браузера для PWA Push); минимальная панель оператора (жалобы, удаление ПДн по 152-ФЗ, логи очередей); версионированное агент-готовое API со скоупированными токенами и журналом операций.

**Non-Functional Requirements (22 требования, NFR1–NFR22):**
- **Скорость и медиа:** мобильный 4G `LCP ≤ 2,0 сек` на витрине и лендинге (`NFR1`), API `p95 ≤ 300 мс` (`NFR2`), живые обновления `≤ 1–2 сек` (`NFR3`), сжатие фото в WebP/AVIF `≤ 300 КБ` (`NFR4`), экспорт до 5 000 записей за `≤ 5 сек` (`NFR5`).
- **Безопасность и 152-ФЗ РФ:** TLS 1.2+, серверная изоляция тенантов с `403` и аудит-логом (`NFR7`), размещение БД и бэкапов ПДн строго на серверах в РФ (`NFR8`), удаление/обезличивание ПДн за `≤ 60 сек` (`NFR9`), rate-limiting на авторизацию/OTP/заявки (`NFR10`), скоупированные токены API (`NFR11`).
- **Надёжность и масштаб:** доступность `≥ 99,5 %` (`NFR12`), автовосстановление канала живых обновлений с досылкой событий (`NFR13`), независимые очереди уведомлений с retry/backoff и доставкой `≤ 30 сек` (`NFR14`), бэкапы `RPO ≤ 24 ч / RTO ≤ 4 ч` (`NFR15`), запас до `1 000` мастеров / `100 000` клиентов / `500` одновременных соединений и всплесков `10x` (`NFR17–NFR18`).
- **Доступность и интеграции:** WCAG 2.1 Level A + ключевые AA (`NFR19`), работа OAuth/OTP во встроенных WebView Instagram/ВК/Telegram и iOS Safari (`NFR20`), версионированный OpenAPI (`NFR21`), печатные QR уровня коррекции M/Q (`NFR22`).

**Scale & Complexity:**
- Primary domain: Full-stack Web / Mobile-first PWA с серверными метаданными публичных страниц и асинхронной обработкой уведомлений и медиа.
- Complexity level: Medium (многоканальные внешние интеграции, строгий 152-ФЗ и тенантная изоляция, живые обновления и агент-готовый API-first дизайн).
- Estimated architectural components: 8 логических блоков (Публичный веб-контур `/` и `/@slug`, SPA-кабинеты на Vue 3 + Vite, Core API и доменные сервисы, Слой живых событий, Асинхронные очереди уведомлений и медиа-обработки, Реляционная БД + объектное хранилище S3, Шлюзы OAuth / OTP / мессенджеров, Контур оператора и аудита 152-ФЗ).

### Technical Constraints & Dependencies

- **Утверждённый фронтенд-стек:** `Vue 3 + Vite` с дизайн-системой «Хрусталь и Нефрит» (`DESIGN.md`, `app/src/ui/tokens.css`, 5 разделов мастера, 3 раздела клиента, настройки в едином экране Профиля без отдельного каталога модулей).
- **Единый домен с `/@slug`:** короткие адреса витрин на одном домене обеспечивают общий аккаунт клиента между мастерами и устойчивое first-party хранение QR-метки; личные домены мастеров вне MVP.
- **Гибридная отдача страниц:** публичный лендинг (`/`) и витрины (`/@slug`) должны отдавать серверные HTML/OpenGraph-метаданные и быстрый первый экран (SSR / пререндер / edge-метаданные), тогда как кабинеты мастера и клиента работают как быстрый SPA/PWA.
- **Вне 289-ФЗ и 54-ФЗ:** платформа не участвует в расчётах и логистике (СДЭК и Почта России — только фиксация выбора, адреса и трек-номера; доставка оплачивается клиентом при получении).
- **Задел под Этап 2 (3085-1) и Growth (ИИ-агент, видеовизитка, квизы, слоты, баунти):** модель данных и API не должны жёстко замыкаться на коммерческую розницу и должны допускать привязку внешнего кооперативного идентификатора и подключение настраиваемых функций без ломки схемы.

### Cross-Cutting Concerns Identified

1. **Тенантная изоляция при едином аккаунте клиента:** один `User` может быть клиентом у десятков мастеров и одновременно сам быть мастером; любая выборка CRM, заказов, QR и экспорта строго фильтруется по `master_id` на уровне серверной политики доступа.
2. **Жизненный цикл ПДн и 152-ФЗ:** разделение анонимных действий и точек сбора ПДн, фиксация согласий, безопасное обезличивание при удалении без нарушения целостности финансовой/заказной статистики мастера.
3. **Идемпотентность и доставка событий:** защита от дублей заявок, двойного начисления бонусов, повторной отправки OTP/анонсов и потери живых обновлений при переключении мобильной сети.
4. **Агент-готовность (API-first):** единая бизнес-логика и валидация для UI и будущего ИИ-агента, структурированные коды ошибок и аудит действий.
5. **Устойчивость к WebView соцсетей (iOS/Android):** OAuth, OTP и передача QR-метки через `localStorage` + first-party cookie + URL-параметры без потери состояния при редиректах.

## Starter Template Evaluation

### Primary Technology Domain

Full-stack Web / Mobile-first PWA с серверной отдачей SEO/OpenGraph-метаданных и высокопроизводительным API в формате **единого нативного исполняемого файла** (Rust + встроенный Vue 3).

### Starter Options Considered

1. **Nuxt 4 + NestJS v12 (TypeScript full-stack):** требует два Node.js-рантайма, потребляет заметную память в простое и создаёт тяжёлую локальную сборку — отклонён из-за ресурсных ограничений серверов.
2. **FastAPI (Python) + Vue 3 SPA:** требует Python-окружения, отдельных воркеров и отдельной раздачи статики; ниже предсказуемость по памяти и конкурентности под длительными живыми соединениями — отклонён.
3. **Rust WASM (Leptos / Dioxus / Yew) и Flutter Web:** тяжёлая первичная загрузка `.wasm` / `CanvasKit` (300 КБ – несколько МБ), проигрывают по скорости старта на мобильном 4G и в WebView соцсетей — отклонены.
4. **Rust (`axum 0.8.9` + `sqlx 0.9.1`) + встроенный фронтенд `Vue 3 + Vite` (`rust-embed 8.14.0`) [ВЫБРАНО]:** единый нативный бинарник (~18–25 МБ, < 25 МБ RAM в простое), нулевой Node.js-рантайм в проде, микросекундная подстановка OpenGraph и начальных данных для `/` и `/@slug`, встроенные SQL-миграции и сборка строго в GitHub Actions с выкладкой готового бинарника по колбэку/хуку.

### Selected Starter: Custom Workspace `Rust Axum + Embedded Vue 3 (Vite)`

**Rationale for Selection:**
- **Экономия ресурсов и скорость:** один бинарник обслуживает API, живые обновления, фоновые воркеры и раздачу статики Vue 3 без Docker-зоопарка и без Node.js/Python на сервере.
- **Сборка вне рабочего сервера:** GitHub Actions выполняет сборку `web/dist` и `cargo build --release`; на целевой сервер в РФ доставляется готовый артефакт через webhook/колбэк деплоя с перезапуском `systemd`-службы менее чем за секунду.
- **Прямое переиспользование прототипа:** утверждённый дизайн «Хрусталь и Нефрит» (`app/src/ui/`, `tokens.css`) переносится в `web/` без переписывания под чужой SSR-фреймворк.
- **Чистое разделение со 2-м этапом (кооперация):** кооперативная платформа строится отдельным соседним сервисом и связывается через внешнюю авторизацию/идентификатор без утяжеления ядра `master-platform`.

**Initialization Commands:**

```bash
# 1. Инициализация Rust-сервера (MSRV 1.94+)
cargo new server --name master-platform-server

# 2. Инициализация боевого Vue 3 + Vite + TypeScript фронтенда (с переносом токенов и UI из прототипа app/)
pnpm create vue@latest web -- --ts --router --pinia --vitest --eslint-with-prettier
```

**Architectural Decisions Provided by Starter:**

**Language & Runtime:**
- **Backend:** Rust (stable `1.94+`), асинхронный рантайм `tokio 1.x`, веб-фреймворк `axum 0.8.9`, HTTP-middleware `tower-http` (gzip/brotli, CORS, tracing, таймауты).
- **Frontend:** TypeScript + `Vue 3` (`Composition API`, `<script setup>`), `Vue Router`, `Pinia`, `vite-plugin-pwa` (Service Worker + Web App Manifest для установки на iOS/Android).

**Styling Solution:**
- Собственная дизайн-система «Хрусталь и Нефрит» (`DESIGN.md`, `tokens.css`, светлая и тёмная темы, `Geologica` + `Onest`, модульные компоненты без тяжёлых UI-фреймворков).

**Build Tooling & Single-Binary Packaging:**
- `Vite` собирает `web/dist` с хэшированными чанками (`/assets/*`, `Cache-Control: immutable`).
- `rust-embed 8.14.0` упаковывает `web/dist` внутрь бинарника при `--release` (в dev-режиме читает с диска).
- Axum перехватывает запросы к `/` и `/@slug` и динамически подставляет в `index.html` актуальные `<title>`, `OpenGraph`, `robots` (`noindex` при скрытой витрине) и `window.__INITIAL_STATE__` — мгновенный первый экран и корректные превью в Telegram/ВК/Яндексе без Node SSR.
- GitHub Actions (`release.yml`) компилирует `web` + `server` (с кэшем `Swatinem/rust-cache`), публикует бинарник и дёргает деплой-колбэк на целевом сервере РФ.

**Database & Migrations:**
- `PostgreSQL 17/18` + `sqlx 0.9.1` (проверяемые при компиляции запросы, нативные SQL-миграции, вшитые в бинарник через `sqlx::migrate!()`).
- Встроенная очередь задач в PostgreSQL (`SELECT ... FOR UPDATE SKIP LOCKED`) для уведомлений, рассылок и фоновой обработки — на MVP отдельный Redis не требуется.

**API Contract & Media:**
- `utoipa 6.0.0` генерирует машиночитаемую спецификацию OpenAPI прямо из Rust-типов обработчиков (готовый контракт для будущего ИИ-агента и генерации TS-типов фронтенда).
- Обработка фото в WebP (`image` / `webp`) и генерация печатных QR (PNG/SVG/PDF) выполняются нативно внутри бинарника; медиафайлы хранятся в S3-совместимом бакете в РФ.

**Testing Framework:**
- Backend: встроенный `cargo test` + интеграционные тесты API против тестового PostgreSQL в CI GitHub Actions.
- Frontend: `Vitest` для модульных проверок логики и компонентов.

**Code Organization:**
- Корень репозитория делится на два чётких каталога: `server/` (Rust-бэкенд и вшивка статики) и `web/` (Vue 3 + Vite SPA/PWA), плюс `.github/workflows/` для удалённой сборки и деплой-колбэка.

**Note:** Инициализация каркаса `server/` и перенос `web/` с пайплайном сборки на GitHub Actions станут первой историей реализации.

## Core Architectural Decisions

### Decision Priority Analysis

**Critical Decisions (блокируют реализацию):**
- Чистая архитектура (Ports & Adapters) на базе Cargo workspace из 4 слоёв (`domain` → `application` → `infrastructure` → `interfaces/server`) с 7 вертикальными срезами (`identity`, `showcase`, `qr`, `orders`, `crm`, `messaging`, `operator`).
- Единая реляционная схема в PostgreSQL 17/18 (`sqlx 0.9.1`) с жёсткой тенантной изоляцией по `master_id` при едином аккаунте `users` и транзакционной очередью задач (`SKIP LOCKED`) без Redis на MVP.
- Встроенный модуль авторизации в Rust (HTTP-only сессии, VK ID, Яндекс ID, Telegram Login, Email OTP через `lettre 0.11`) и аудит согласий/удаления ПДн по 152-ФЗ.
- Контракт REST `/api/v1/*` + OpenAPI 3.1 (`utoipa 6.0.0`) + живой канал обновлений на SSE (`axum::response::Sse`, `Last-Event-ID`).
- Проксирование через **Nginx** и сборка бинарника на **GitHub Actions** с выкладкой на целевой сервер в РФ через колбэк **Semaphore**.

**Important Decisions (формируют качество):**
- Серверная подстановка OpenGraph, `robots` и `window.__INITIAL_STATE__` в `index.html` внутри Axum (`rust-embed 8.14.0`).
- Нативное сжатие медиа в WebP (`≤ 300 КБ`) и хранение в S3-бакете в РФ; нативная генерация QR (`qrcode 0.15.0`) и Excel (`rust_xlsxwriter 0.107.0`).
- Автогенерация TypeScript-клиента фронтенда из `openapi.json` (`openapi-typescript`).

**Deferred Decisions (Post-MVP):**
- Горизонтальное масштабирование событий через Redis Pub/Sub (потребуется только при выходе за пределы одного Rust-инстанса > 5 000–10 000 одновременных соединений).
- Связка с соседним кооперативным сервисом (Этап 2, 3085-1) через таблицу `auth_identities` (`provider = 'coop_ext'`) без объединения кодовых баз.
- Авторасчёт тарифов СДЭК/Почты по API (только если на этапе роста мастер укажет габариты позиций).

---

### Clean Architecture & Domain Slices (Ports & Adapters)

Границы слоёв проверяет компилятор Rust на уровне `Cargo.toml` в workspace:

1. **`crates/domain` (чистое ядро, ноль зависимостей от БД, HTTP и внешних SDK):**
   - Сущности и Value Objects: `User`, `MasterProfile`, `Slug`, `CatalogItem`, `MoneyKopeks` (`i64`), `PrepayRule`, `QrCode`, `MasterClient`, `Order` (отдельные машины состояний для `item` и `service`), `HandoverDetails`, `BonusBalance`, `BonusEntry`, `Announcement`, `NotificationChannel`, `ConsentRecord`, `ApiToken`.
   - Доменные инварианты и ошибки (`DomainError`): валидация `slug`, расчёт предоплаты и остатка с опциональной копеечной подсказкой, лимит списания бонусов, разрешённые переходы статуса заказа, недельный антиспам-лимит анонсов, обязательный `MasterId` для тенантной изоляции.
   - Порты (`trait`-интерфейсы):
     - Репозитории: `UserRepo`, `MasterRepo`, `CatalogRepo`, `QrRepo`, `ClientCrmRepo`, `OrderRepo`, `BonusRepo`, `AnnouncementRepo`, `ChannelRepo`, `AuditRepo`, `JobQueuePort`.
     - Внешние шлюзы: `OAuthProviderPort`, `EmailSenderPort`, `TelegramBotPort`, `VkBotPort`, `MaxBotPort`, `WebPushPort`, `MediaStoragePort`, `ImageProcessorPort`, `QrRendererPort`, `ExportWriterPort`, `EventBusPort`, `ClockPort`.
2. **`crates/application` (use cases, зависит только от `domain`) — 7 вертикальных срезов:**
   - `identity` — вход через VK / Яндекс / Telegram, запрос и проверка Email OTP, привязка и подтверждение email, фиксация согласий 152-ФЗ, управление API-токенами.
   - `showcase` — создание витрины, настройки мастера (оплата, самовывоз, СДЭК/Почта, бонусы, функции, поиск), CRUD позиций, загрузка фото, публичная витрина.
   - `qr` — создание QR, закрепление активного QR, фиксация сканирования, генерация макета PNG/SVG/PDF, статистика.
   - `orders` — создание заявки (бонусы + копейки + способ получения), отметка «Я оплатил», подтверждение предоплаты / полной оплаты / доплаты остатка, взятие в работу, «Готов — оповестить клиента» (самовывоз / трек-номер), завершение и отмена.
   - `crm` — автосоздание и склейка клиента с бессрочным закреплением `source_qr_id`, ручное добавление клиента, заметки, поиск, экспорт CSV/XLSX, «Мои мастера», ручное начисление бонусов.
   - `messaging` — подключение каналов (токен привязки бота / OTP email / Push), обработка вебхуков ботов, вкл/выкл канала, отправка анонса с антиспам-лимитом, отписка в 1 клик, воркер доставки.
   - `operator` — жалобы, модерация аккаунта/витрины, удаление и обезличивание ПДн по 152-ФЗ (≤ 60 сек) с аудит-логом, инспекция очередей.
3. **`crates/infrastructure` (адаптеры, реализуют порты `domain`):**
   - `postgres/` (`sqlx 0.9.1`, вшитые миграции, `SKIP LOCKED` очередь задач), `s3/` (S3 РФ + перекодировка WebP ≤ 300 КБ), `auth/` (OAuth2 VK/Яндекс, Telegram HMAC, `lettre 0.11`), `notify/` (Telegram/VK/MAX Bot API, `web-push 0.11.0`, Email), `export/` (`rust_xlsxwriter 0.107.0`, CSV UTF-8 BOM, `qrcode 0.15.0`), `realtime/` (`tokio::sync::broadcast` + буфер для `Last-Event-ID`).
4. **`crates/server` (интерфейсы транспорта и Composition Root):**
   - `http/` (`axum 0.8.9`, `/api/v1/*`, экстракторы `AuthUser` / `MasterScope` / `OperatorScope`, `tower_governor 0.8.0`, SSE `/api/v1/events/stream`, вебхуки ботов, `utoipa 6.0.0`), `web_embed/` (`rust-embed 8.14.0` + инъекция OpenGraph / `noindex` / `window.__INITIAL_STATE__`), `workers/` (фоновый цикл `jobs`), `main.rs`.

---

### Data Architecture

- **СУБД:** `PostgreSQL 17.12` или `18.7` (сервер в РФ, 152-ФЗ) + `sqlx 0.9.1` с проверкой SQL-запросов на этапе компиляции и вшитыми миграциями (`sqlx::migrate!()` под `pg_advisory_lock`).
- **Ключевые таблицы:** `users`, `auth_identities`, `sessions`, `email_otps`, `masters`, `catalog_items` (суммы строго в `BIGINT` копейках, без `FLOAT`), `qr_codes`, `master_clients` (бессрочный `source_qr_id` / `source_label`, склейка офлайн-записей по `user_id`), `orders`, `bonus_ledger` (журнал с `idempotency_key UNIQUE`), `announcements`, `announcement_deliveries`, `notification_channels`, `jobs` (`FOR UPDATE SKIP LOCKED`), `consent_audit_log`, `api_tokens`, `api_audit_log`, `abuse_reports`.
- **Хранилище медиа:** S3-совместимый бакет в РФ; нативное перекодирование загружаемых фото в WebP (`≤ 300 КБ` для превью).
- **Экспорт базы:** потоковая выгрузка CSV (UTF-8 BOM) и `.xlsx` (`rust_xlsxwriter 0.107.0`) по индексу `master_id` за `< 1 сек` на 5 000 записей.

---

### Authentication & Security

- **Встроенный модуль входа в Rust:** непрозрачные сессии в cookie `HttpOnly; Secure; SameSite=Lax; Path=/` (хэш в `sessions`), OAuth2 ВКонтакте ID и Яндекс ID, проверка HMAC Telegram Login, 6-значный Email OTP (TTL 10 мин, хэш в `email_otps`, `lettre 0.11`).
- **Подтверждение Email:** обязательная проверка одноразовым кодом OTP как при регистрации по email, так и при включении email-уведомлений в профиле.
- **Устойчивость к WebView:** передача `qr_src` через подписанный OAuth `state` + `localStorage` + first-party cookie без искусственного срока сброса.
- **Тенантная изоляция:** экстракторы `MasterScope` и `OperatorScope` в Axum + обязательный фильтр `WHERE master_id = $1` на каждом запросе; чужие ресурсы возвращают `403` с записью в журнал безопасности.
- **Токены внешнего API (будущий ИИ-агент):** префиксные Bearer-токены (`mp_live_...`), хранятся в БД как SHA-256 хэш, ограничены `scopes`, без права массовой отправки анонсов без подтверждения мастера.
- **Защита и 152-ФЗ:** `tower_governor 0.8.0` rate-limiting на публичных маршрутах; транзакционное обезличивание ПДн по запросу 152-ФЗ за `≤ 60 сек` с записью в `consent_audit_log`.

---

### API & Communication Patterns

- **REST API `/api/v1/*` + OpenAPI 3.1 (`utoipa 6.0.0`):** единый формат ошибок `{ "error": { "code": "...", "message": "...", "details": {} } }`, заголовок `Idempotency-Key` на критичных POST-операциях.
- **Живые обновления — Server-Sent Events (SSE):** `GET /api/v1/events/stream` на встроенном `axum::response::Sse`, шина `tokio::sync::broadcast` + буфер досылки по `Last-Event-ID`, heartbeat 20 сек, автоматическое восстановление связи на 4G.
- **Подключение каналов уведомлений:** для Telegram / ВКонтакте / MAX — генерация одноразового токена привязки (TTL 15 мин) и deep-link на бота с фиксацией `external_chat_id` по вебхуку; для Email — OTP-код; для PWA — VAPID (`web-push 0.11.0`). Асинхронная доставка очередью `jobs` с экспоненциальным backoff и дедупликацией.

---

### Frontend Architecture

- **Vue 3 + TypeScript + Vite (`web/`):** маршруты `/`, `/@:slug`, `/app/master/*` (5 разделов + профиль), `/app/client/*` (3 раздела + профиль), `/admin/*`; модульные Pinia-сторы (`authStore`, `masterStore`, `clientStore`, `realtimeStore` на едином SSE); автогенерируемые TS-типы из `openapi.json` (`openapi-typescript`).
- **PWA и дизайн-система:** `vite-plugin-pwa` (кэш App Shell, самохостинг шрифтов `Geologica` и `Onest` в `web/public/fonts/`, кэш активного QR и последних заказов для ярмарок со слабым сигналом); прямой перенос `tokens.css` и компонентов «Хрусталь и Нефрит» из `DESIGN.md`.

---

### Infrastructure & Deployment

- **Среда исполнения (VPS в РФ):** **Nginx** (TLS 1.2+/HTTP2, Let's Encrypt, прокси на `127.0.0.1:8080`, отдельный блок `location /api/v1/events/stream` с `proxy_buffering off; proxy_cache off; proxy_read_timeout 3600s;` для SSE), `systemd`-служба `master-platform` (`Restart=always`, `MemoryMax=512M`), `PostgreSQL 17/18` + ежедневный `pg_dump` в S3-бакет в РФ (хранение ≥ 14 дней).
- **Сборка и деплой (GitHub Actions → Semaphore):**
  1. GitHub Actions (`release.yml`) запускает `vitest`, собирает `web/dist`, гоняет `cargo test`, компилирует единый release-бинарник (`Swatinem/rust-cache`), публикует бинарник и `SHA256SUMS` в GitHub Releases.
  2. Финальный шаг GitHub Actions вызывает колбэк-вебхук **Semaphore** с версией релиза.
  3. Ansible-плейбук в **Semaphore** скачивает бинарник на сервер в РФ, сверяет SHA-256, атомарно переключает симлинк `/opt/master-platform/current`, перезапускает `systemd`-службу и проверяет `/healthz` (при сбое откатывает симлинк).
- **Наблюдаемость:** JSON-логи (`tracing` → `journald`), эндпоинты `/healthz` и `/metrics` (формат Prometheus).

### Decision Impact Analysis

**Implementation Sequence:**
1. Инициализация Cargo workspace (`domain`, `application`, `infrastructure`, `server`) + `web/` + workflow сборки в GitHub Actions и плейбук Semaphore.
2. Базовая схема PostgreSQL + миграции + модуль `identity` (сессии, OAuth, Email OTP, 152-ФЗ).
3. Срезы `showcase` и `qr` + `web_embed` с OpenGraph-подстановкой для `/` и `/@slug`.
4. Срезы `orders` и `crm` + SSE-шина живых обновлений + экспорт CSV/XLSX.
5. Срез `messaging` (онбординг каналов, боты, очередь `jobs`, анонсы) + срез `operator` + OpenAPI-контракт агентского доступа.

**Cross-Component Dependencies:**
- Схема `openapi.json` из `crates/server` служит единственным источником TS-типов для `web/`.
- Перенос `web/dist` в `crates/server` выполняется перед `cargo build --release` в одном шаге CI, гарантируя синхронность версий фронта и API в каждом бинарнике.

## Implementation Patterns & Consistency Rules

### Pattern Categories Defined

Зафиксировано **6 групп правил** (именование, структура чистой архитектуры, дисциплина миграций БД, форматы API и данных, события/очереди, обработка ошибок и состояний), закрывающих основные точки расхождений между исполнителями.

---

### Naming Patterns

**Database Naming Conventions (PostgreSQL):**
- Таблицы: `snake_case`, множественное число (`users`, `master_clients`, `catalog_items`, `qr_codes`, `bonus_ledger`, `jobs`).
- Первичные ключи: `id UUID` (UUIDv7, сортируемый по времени).
- Внешние ключи: `<singular>_id` (`master_id`, `client_id`, `source_qr_id`).
- Индексы и ограничения: `idx_<table>_<cols>`, `uq_<table>_<cols>`, `fk_<table>_<ref>`.
- Денежные колонки: строго целые копейки `*_kopeks BIGINT` (никаких `FLOAT`/`DOUBLE`).
- Временные метки: `*_at TIMESTAMPTZ` в UTC (`created_at`, `updated_at`, `email_verified_at`).

**API Naming Conventions (`/api/v1/*`):**
- Пути ресурсов: множественное число, `kebab-case` (`/api/v1/master/catalog-items`, `/api/v1/master/qr-codes`, `/api/v1/client/masters`).
- Параметры пути (Axum 0.8): `{id}`, `{slug}` (`/api/v1/public/masters/{slug}`, `/api/v1/master/orders/{id}/confirm-payment`).
- Поля JSON и query-параметры: единый `snake_case` по всей цепочке PostgreSQL → Rust → OpenAPI → TypeScript (без ручных преобразований `snake_case ↔ camelCase`).
- Служебные заголовки: `Idempotency-Key`, `Last-Event-ID`, `X-Request-Id`.

**Code Naming Conventions:**
- **Rust (`crates/*`):** файлы и модули — `snake_case`; сущности и типы — `PascalCase`; порты строго с суффиксом `Repo` или `Port` (`OrderRepo`, `MediaStoragePort`); use cases — глагол действия (`ConfirmPayment`, `NotifyOrderHandover`); адаптеры — префикс технологии (`PgOrderRepo`, `S3MediaStorage`, `TgBotAdapter`).
- **Vue 3 (`web/`):** SFC-компоненты — `PascalCase` (`OrderCard.vue`, `QrPassCard.vue`); composables — `use<Name>.ts` (`useRealtime.ts`, `useQrSource.ts`); Pinia-сторы — `<domain>Store.ts`; CSS-переменные — строго токены из `tokens.css` (`DESIGN.md`).

---

### Structure Patterns

**Clean Architecture Dependency Rule (контроль через `Cargo.toml`):**
- `crates/domain` — ноль зависимостей от `sqlx`, `axum`, `reqwest`, `lettre`, S3.
- `crates/application` — зависит исключительно от `crates/domain`.
- `crates/infrastructure` — зависит от `crates/domain` и реализует его `trait`-порты.
- `crates/server` — Composition Root, зависит от `domain`, `application`, `infrastructure`, собирает HTTP-роуты, `rust-embed` и воркеры.

**Separation of Responsibilities & Tests:**
- Axum-хендлеры не содержат бизнес-правил: только десериализация, экстракторы доступа (`AuthUser` / `MasterScope` / `OperatorScope`), вызов use case и маппинг `DomainError` в HTTP-ответ.
- Vue-компоненты не хранят сложную бизнес-математику и не ходят в `fetch` напрямую — только через типизированный API-клиент и Pinia-сторы.
- Модульные тесты домена и use cases (на in-memory mock-портах) лежат рядом (`#[cfg(test)] mod tests`); интеграционные тесты HTTP + PostgreSQL — в `crates/server/tests/`; тесты фронтенда — рядом `*.spec.ts` (Vitest).

---

### Database Migrations Discipline (`sqlx`)

- **Строгая последовательность и нумерация:** миграции хранятся в `crates/infrastructure/migrations/` в формате UTC-метки `YYYYMMDDHHMMSS_<snake_name>.sql` (создаются через `sqlx migrate add <name>`). При слиянии веток запрещено добавлять миграцию с версией старше уже применённой в `main` — порядок строго монотонный.
- **Неизменяемость применённых миграций:** файл миграции, попавший в `main`, никогда не редактируется и не удаляется (`sqlx` сверяет контрольную сумму в `_sqlx_migrations`); любые поправки оформляются новой последующей миграцией.
- **Совместимость для безопасного отката (Expand-and-Contract):** разрушительные изменения (удаление/переименование колонок) делаются в два релиза — сначала добавление новой колонки/индекса и переход кода, затем очистка в следующем релизе. Это гарантирует работоспособность предыдущего бинарника при откате симлинка в Semaphore.
- **Автоматическое применение и проверка в CI:** бинарник применяет вшитые миграции (`sqlx::migrate!()`) при старте под `pg_advisory_lock`; GitHub Actions в каждом PR применяет все миграции с чистой БД и проверяет отсутствие дублирующихся или внеочередных версий.

---

### Format Patterns

**API Response & Pagination:**
- Единичный ресурс возвращается напрямую JSON-объектом (без лишней обёртки `{ data: ... }`).
- Списки на растущих таблицах (`orders`, `master_clients`, `announcements`, `bonus_ledger`) используют строго **cursor-based пагинацию** по `(created_at, id)` с форматом `{ "items": [...], "next_cursor": "..." }` — полный перебор таблиц и глубокий `OFFSET` запрещены.

**Unified Error Format:**
- Любая ошибка API возвращает единую структуру:
  ```json
  {
    "error": {
      "code": "ORDER_PAYMENT_ALREADY_CONFIRMED",
      "message": "Оплата по этому заказу уже подтверждена",
      "details": {}
    }
  }
  ```
- Коды ошибок плоские, в `UPPER_SNAKE_CASE`, перечисляются в `DomainError` и документируются в OpenAPI (`utoipa`).

**Data Exchange Formats:**
- Даты: ISO-8601 UTC (`2026-05-18T11:20:00Z`); локализация дат и сумм (`4 500,17 ₽`) выполняется на фронтенде.
- Деньги: целые копейки (`amount_kopeks: 450017`).

---

### Communication Patterns

**Realtime SSE Events (`GET /api/v1/events/stream`):**
- Именование событий: `<slice>.<past_tense_action>` (`order.created`, `order.payment_marked`, `order.payment_confirmed`, `order.handover_notified`, `order.completed`, `bonus.updated`, `announcement.published`).
- Формат конверта SSE:
  ```json
  {
    "event_id": "0196e8c0-...",
    "type": "order.payment_confirmed",
    "occurred_at": "2026-05-18T11:22:04Z",
    "payload": { "order_id": "...", "master_id": "..." }
  }
  ```
- Клиент держит одно SSE-соединение в `realtimeStore`, передаёт `Last-Event-ID` при переподключении и точечно обновляет нужные Pinia-сторы без ручной перезагрузки страницы.

**Transactional Outbox (`jobs`):**
- Постановка задачи в `jobs` (отправка уведомления, рассылка анонса) выполняется в **той же транзакции PostgreSQL**, что и бизнес-операция, с уникальным `idempotency_key` для исключения дублей.

---

### Process Patterns

**Error Handling & PII-Safe Logging:**
- В `domain` и `application` используется `thiserror`; в `server` — единый `IntoResponse` маппер `DomainError → HTTP Status + ApiError`.
- Логирование через `tracing` в JSON со структурными полями `request_id`, `user_id`, `master_id`, `order_id`.
- **Жёсткий запрет (152-ФЗ):** в логах и метриках запрещено печатать ПДн (ФИО, телефон, email, адрес доставки, OTP-коды, токены, сессионные куки).

**Frontend Loading & UI Discipline:**
- Загрузка отображается локально на активной кнопке или скелетоне списка без блокировки всего экрана; подтверждения действий выводятся через `ToastIsland`.
- Все стили используют только CSS-переменные `tokens.css` (`DESIGN.md`); запрещены хардкод-цвета, вложенные карточки и эмодзи вместо `AppIcon.vue`.

---

### Enforcement Guidelines

**Обязательные правила для всех исполнителей и агентов:**
1. Любая новая таблица или запрос CRM/заказов/QR обязан принимать `MasterId` и фильтровать `WHERE master_id = $1`.
2. Новые маршруты API обязаны иметь аннотацию `utoipa::path` для актуальности `openapi.json` и генерации TS-типов.
3. Изменение статуса заказа допустимо только через методы доменной сущности `Order` (`confirm_payment`, `mark_handover`, `complete`), а не прямым `UPDATE orders SET stage = ...`.
4. Запись в `bonus_ledger` и обновление `master_clients.bonus_balance` выполняются строго в одной БД-транзакции с `idempotency_key`.
5. Последовательность и неизменяемость миграций проверяются автоматически в CI на чистой базе перед сборкой релиза.

**Anti-Patterns (запрещено):**
- Импортировать `sqlx`, `axum` или `reqwest` в `crates/domain` или `crates/application`.
- Редактировать применённую миграцию или вставлять миграцию задним числом в историю.
- Хранить суммы в `f64` или `REAL`.
- Делать `SELECT *` без `LIMIT`/курсора по растущим таблицам.
- Обновлять экран клиента/мастера таймерным polling вместо SSE-события.

---

### Living Documentation & Architectural Gates (Храповики)

**Онлайн-документирование внутри репозитория (Docs-as-Code):**
- **`docs/architecture-map.md`** — живая карта проекта: список 7 срезов, таблиц PostgreSQL, событий SSE, фоновых задач `jobs`, подключённых ботов и переменных окружения `.env.example`. Обновляется в том же PR, что и изменение логики или схемы.
- **`docs/decisions/NNNN-<slug>.md` (ADR)** — короткие одностраничные записи ключевых технических решений (контекст → выбранный вариант → последствия), чтобы новый разработчик или агент понимал причины решений без раскопок истории чатов.
- **Онлайн-документация API из кода:** `utoipa 6.0.0` отдаёт актуальный `openapi.json` и интерактивный UI документации API (в dev/staging открыт, в production — под доступом оператора), поэтому описание эндпоинтов физически не расходится с реализацией.

**Архитектурные гейты (храповики) в `.github/workflows/ci.yml`:**
Минимальный набор из 5 автоматических проверок, блокирующих слияние при нарушении границ (без лишней бюрократии):
1. **Гейт чистой архитектуры (`scripts/check-arch-gates.sh`):** проверяет `cargo metadata` и исходники — `crates/domain` не имеет внешних драйверов (`sqlx`, `axum`, `reqwest`, `lettre`, `aws-*`); `crates/application` зависит только от `crates/domain`; HTTP-роуты в `crates/server/src/http/routes/` не импортируют `sqlx` напрямую.
2. **Гейт миграций (`sqlx`):** проверяет строгую монотонность UTC-префиксов в `crates/infrastructure/migrations/`, запрещает правку уже смерженных в `main` миграций (`git diff main...HEAD`) и применяет все миграции с чистой PostgreSQL.
3. **Гейт контракта API ↔ Frontend:** экспортирует `openapi.json` из Rust-кода, сверяет синхронность сгенерированных TS-типов в `web/src/api/` и запускает `vue-tsc` + `vitest`.
4. **Гейт безопасности и тенантной изоляции:** интеграционные тесты в `crates/server/tests/` подтверждают `403` при перекрёстном доступе другого мастера к CRM/заказам/QR/экспорту и корректность обезличивания ПДн по 152-ФЗ.
5. **Гейт живой документации:** при изменении миграций, маршрутов API, `.env.example` или добавлении среза проверяет наличие обновления в `docs/` (для чисто технических рефакторингов допускается явная пометка `no-docs-needed` в PR).

## Project Structure & Boundaries

### Complete Project Directory Structure

```text
master-platform/
├── Cargo.toml                         # Cargo workspace (4 крейта чистой архитектуры)
├── Cargo.lock
├── .env.example                       # Шаблон переменных окружения (БД, S3, OAuth, боты, SMTP, VAPID)
├── PRODUCT.md                         # Продуктовый контекст
├── DESIGN.md                          # Дизайн-система «Хрусталь и Нефрит»
├── docs/
│   ├── architecture-map.md            # Живая карта срезов, таблиц, событий SSE, очередей и ENV
│   └── decisions/                     # ADR (Architecture Decision Records): 0001-*.md
├── scripts/
│   └── check-arch-gates.sh            # Храповик границ чистой архитектуры, миграций и docs-sync
├── .github/
│   └── workflows/
│       ├── ci.yml                     # PR-гейты: храповик архитектуры, миграции, cargo test, OpenAPI diff, vitest
│       └── release.yml                # Сборка web/dist + cargo build --release → GitHub Release → колбэк Semaphore
├── deploy/
│   ├── nginx/
│   │   └── master-platform.conf       # Nginx: TLS, HTTP/2, прокси :8080, SSE без буферизации
│   ├── systemd/
│   │   └── master-platform.service    # Unit-файл: /opt/master-platform/current, MemoryMax=512M
│   └── ansible/
│       └── deploy.yml                 # Плейбук для Semaphore: скачать релиз, SHA-256, симлинк, /healthz, откат
├── crates/
│   ├── domain/                        # СЛОЙ 1: чистое ядро (0 внешних драйверов)
│   │   ├── Cargo.toml
│   │   └── src/
│   │       ├── lib.rs
│   │       ├── error.rs               # DomainError (единые коды ошибок)
│   │       ├── types.rs               # UserId, MasterId, OrderId, MoneyKopeks, Slug, Cursor
│   │       ├── identity/              # User, AuthIdentity, ConsentRecord, ApiToken + порты
│   │       ├── showcase/              # MasterProfile, CatalogItem, PrepayRule, DeliverySettings + порты
│   │       ├── qr/                    # QrCode, QrStats + QrRepo, QrRendererPort
│   │       ├── orders/                # Order (item/service state machine), HandoverDetails + OrderRepo
│   │       ├── crm/                   # MasterClient, BonusEntry + ClientCrmRepo, BonusRepo, ExportWriterPort
│   │       ├── messaging/             # Announcement, NotificationChannel, Job + порты шлюзов и EventBusPort
│   │       └── operator/              # AbuseReport, AuditEntry + AuditRepo
│   ├── application/                   # СЛОЙ 2: use cases (зависит только от domain)
│   │   ├── Cargo.toml
│   │   └── src/
│   │       ├── lib.rs
│   │       ├── identity/              # LoginWithOAuth, RequestEmailOtp, VerifyEmailOtp, LinkEmailWithOtp, ManageApiTokens
│   │       ├── showcase/              # CreateMasterProfile, UpdateMasterSettings, UpsertCatalogItem, UploadItemPhoto
│   │       ├── qr/                    # CreateQrCode, PinQrCode, TrackQrScan, RenderQrPrintable
│   │       ├── orders/                # CreateClientOrder, MarkClientPaid, ConfirmPayment, ConfirmRemainder, NotifyHandover, CompleteOrder
│   │       ├── crm/                   # UpsertClientOnActivity, AddManualClient, SearchClients, ExportClients, ListMyMasters
│   │       ├── messaging/             # StartChannelConnect, CompleteBotBind, SendAnnouncement, UnsubscribeFromMaster, ProcessJob
│   │       └── operator/              # CreateAbuseReport, ModerateMaster, Execute152FzDeletion, InspectQueues
│   ├── infrastructure/                # СЛОЙ 3: адаптеры (реализуют порты domain)
│   │   ├── Cargo.toml
│   │   ├── migrations/                # Строго последовательные UTC-миграции sqlx (YYYYMMDDHHMMSS_*.sql)
│   │   └── src/
│   │       ├── lib.rs
│   │       ├── postgres/              # Pg*Repo на sqlx 0.9.1, транзакции, PgJobQueue (SKIP LOCKED)
│   │       ├── s3/                    # S3MediaStorage (РФ) + WebpImageProcessor (≤ 300 КБ)
│   │       ├── auth/                  # VkOAuthAdapter, YandexOAuthAdapter, TelegramVerify, SmtpEmailAdapter (lettre)
│   │       ├── notify/                # TgBotAdapter, VkBotAdapter, MaxBotAdapter, WebPushAdapter (web-push)
│   │       ├── export/                # CsvXlsxExportWriter (rust_xlsxwriter), QrRenderer (qrcode PNG/SVG/PDF)
│   │       └── realtime/              # BroadcastEventBus (tokio::sync::broadcast + Last-Event-ID буфер)
│   └── server/                        # СЛОЙ 4: транспорт, вшивка фронта и Composition Root
│       ├── Cargo.toml
│       ├── tests/                     # Интеграционные тесты HTTP + PostgreSQL (изоляция тенантов, заказы, 152-ФЗ)
│       └── src/
│           ├── main.rs                # Composition Root, sqlx::migrate!(), старт Axum и воркеров
│           ├── config.rs              # Типизированная загрузка ENV
│           ├── http/
│           │   ├── mod.rs             # Сборка Router, tower-http, tower_governor, OpenAPI (utoipa)
│           │   ├── extractors.rs      # AuthUser, MasterScope, OperatorScope, ApiTokenScope
│           │   ├── error.rs           # Маппер DomainError → HTTP + ApiError JSON
│           │   ├── routes/            # Тонкие контроллеры по 7 срезам + /healthz + /metrics
│           │   ├── sse.rs             # GET /api/v1/events/stream (heartbeat + Last-Event-ID)
│           │   └── webhooks.rs        # Вебхуки ботов Telegram / ВКонтакте / MAX
│           ├── web_embed/
│           │   └── mod.rs             # rust-embed web/dist + инъекция OpenGraph / noindex / __INITIAL_STATE__
│           └── workers/
│               └── mod.rs             # Фоновый цикл обработки jobs (уведомления, анонсы, очистка истёкших OTP)
└── web/                               # Vue 3 + TypeScript + Vite PWA (вшивается в бинарник)
    ├── package.json
    ├── vite.config.ts                 # Vite + vite-plugin-pwa
    ├── public/
    │   └── fonts/                     # Самохостинг Geologica и Onest (WOFF2)
    └── src/
        ├── main.ts
        ├── router/                    # /, /@:slug, /app/master/*, /app/client/*, /admin/*
        ├── api/                       # Сгенерированные из openapi.json типы + типизированный fetch-клиент
        ├── stores/                    # authStore, masterStore, clientStore, realtimeStore (SSE)
        ├── composables/               # useQrSource.ts (localStorage + cookie), useRealtime.ts
        ├── ui/                        # Дизайн-система «Хрусталь и Нефрит» (tokens.css, base.css, components/)
        └── screens/
            ├── public/                # LandingPage.vue (/), PublicStorefront.vue (/@:slug)
            ├── master/                # MasterOrders, MasterShowcase, MasterClients, MasterBroadcasts, MasterQrCodes
            ├── client/                # ClientMasters, ClientOrders, ClientAnnouncements
            ├── shared/                # ProfileSettings (все настройки, каналы, доставка, экспорт CSV/XLSX)
            └── admin/                 # OperatorPanel (жалобы, удаление ПДн 152-ФЗ, очереди)
```

---

### Architectural Boundaries

- **API Boundary (`/api/v1/*`):** внешняя граница разделена на 5 зон доступа:
  - `/api/v1/public/*` — анонимный просмотр витрины, сканирование QR, вход/OTP (защищены rate-limiting).
  - `/api/v1/client/*` — единый аккаунт клиента (`AuthUser`): «Мои мастера», заявки, «Я оплатил», отписка, профиль.
  - `/api/v1/master/*` — строго через `MasterScope` (либо `ApiTokenScope` с проверкой `scopes` для будущего ИИ-агента).
  - `/api/v1/events/stream` — персональный SSE-поток событий текущего пользователя/мастера.
  - `/api/v1/admin/*` — строго `OperatorScope` (жалобы, удаление 152-ФЗ, мониторинг очередей).
- **Port & Adapter Boundary:** `application` никогда не обращается к `sqlx`, `reqwest` или S3 напрямую — только через `trait`-порты из `domain`. Замена SMTP, S3 или мессенджера локализована в одном файле `crates/infrastructure/`.
- **Data Boundary:** каждая таблица бизнес-данных мастера содержит индексированный `master_id`; перекрёстный доступ между мастерами исключён на уровне экстрактора `MasterScope` и обязательного SQL-условия `WHERE master_id = $1`.
- **Web Embed Boundary:** `web/dist` компилируется отдельно на GitHub Actions и подключается только в `crates/server/src/web_embed/`.

---

### Requirements to Structure Mapping

| Группа требований (PRD) | Backend (`domain` + `application` + `infrastructure`) | Transport (`server`) & Frontend (`web`) |
| :--- | :--- | :--- |
| **FR1–FR7** (Лендинг, единый аккаунт, OAuth, Email OTP, 152-ФЗ) | `identity/` + `postgres/users,sessions,otps,consents` + `auth/` | `routes/auth.rs`, `web_embed/`, `LandingPage.vue`, `ProfileSettings.vue` |
| **FR8–FR15** (Витрина `/@slug`, 4 категории, фото, предоплаты, SEO) | `showcase/` + `postgres/masters,catalog_items` + `s3/` | `routes/showcase.rs`, `web_embed/` (OG/noindex), `MasterShowcase.vue`, `PublicStorefront.vue` |
| **FR16–FR20** (Размеченные QR, бессрочная метка, печатный макет) | `qr/` + `postgres/qr_codes` + `export/qr_renderer.rs` | `routes/qr.rs`, `useQrSource.ts`, `MasterQrCodes.vue` |
| **FR21–FR29** (Заявки, самовывоз/СДЭК/Почта, статусы, ручные оплаты, SSE) | `orders/` + `postgres/orders` + `realtime/` | `routes/orders.rs`, `sse.rs`, `MasterOrders.vue`, `ClientOrders.vue` |
| **FR30–FR36** (Изолированная CRM, склейка офлайн-клиента, экспорт CSV/XLSX) | `crm/` + `postgres/master_clients` + `export/csv_xlsx.rs` | `routes/crm.rs`, `MasterClients.vue`, экспорт в `ProfileSettings.vue` |
| **FR37–FR42** (Бонусный баланс мастера, журнал, «Мои мастера») | `crm/` + `postgres/bonus_ledger` | `routes/client.rs`, `ClientMasters.vue`, `PublicStorefront.vue` |
| **FR43–FR48** (Анонсы, лимиты, отписка, онбординг каналов, боты) | `messaging/` + `postgres/announcements,channels,jobs` + `notify/` | `routes/messaging.rs`, `webhooks.rs`, `workers/`, `MasterBroadcasts.vue`, `ClientAnnouncements.vue` |
| **FR49–FR53** (Оператор 152-ФЗ, жалобы, агент-готовое API, аудит) | `operator/` + `identity/api_tokens` + `postgres/audit` | `routes/admin.rs`, `http/mod.rs` (`utoipa` OpenAPI), `OperatorPanel.vue` |

---

### Integration Points & Data Flow

- **Поток заявки с витрины до уведомления:** `PublicStorefront.vue` → `POST /api/v1/client/orders` (`Idempotency-Key`) → `CreateClientOrder` (в одной транзакции: создание `orders`, привязка/склейка `master_clients` с бессрочным `source_qr_id`, списание в `bonus_ledger`, запись задачи в `jobs`) → после `COMMIT` публикация в `EventBusPort` (мгновенный SSE в `MasterOrders.vue`) + фоновый воркер доставляет уведомление мастеру по подключённым каналам (Telegram / ВК / MAX / Email / PWA Push).
- **Поток релиза (нулевая нагрузка на серверы):** Push `main` → GitHub Actions (`release.yml`: сборка `web/dist` → `cargo build --release` → публикация артефакта и `SHA256SUMS` в GitHub Releases) → POST-колбэк в **Semaphore** → `deploy/ansible/deploy.yml` скачивает бинарник на VPS РФ, проверяет SHA-256, переключает симлинк `/opt/master-platform/current`, перезапускает `systemd` (выполняются вшитые миграции `sqlx`) и проверяет `/healthz` через локальный порт за Nginx.

## Architecture Validation Results

### Coherence Validation ✅

**Decision Compatibility:**
- Версии компонентов полностью совместимы: `Rust 1.94+` закрывает требования `sqlx 0.9.1` (1.94+), `utoipa 6.0.0` (1.88+), `axum 0.8.9` (1.80+), `rust-embed 8.14.0`, `lettre 0.11`, `web-push 0.11.0`, `qrcode 0.15.0`, `rust_xlsxwriter 0.107.0` и `tower_governor 0.8.0`.
- Вшивание `web/dist` (Vue 3 + Vite) в единый Rust-бинарник и раздача через Nginx + `systemd` устраняют конфликт версий фронта и API и исключают Node.js-рантайм на сервере.
- Отказ от Redis на MVP за счёт PostgreSQL `SKIP LOCKED` + `tokio::sync::broadcast` минимизирует число движущихся частей и потребление RAM.

**Pattern Consistency:**
- Сквозной `snake_case` (PostgreSQL → Rust → OpenAPI → сгенерированные TS-типы), хранение денег в `BIGINT` копейках, единый `ApiError` и cursor-based пагинация исключают типовые рассинхроны между слоями.
- Строгие правила миграций `sqlx` (UTC-последовательность, неизменяемость, Expand-and-Contract) согласованы с механизмом отката симлинка в Semaphore.

**Structure Alignment:**
- Границы 4 крейтов Cargo workspace (`domain` → `application` → `infrastructure` → `server`) физически проверяются компилятором Rust и точно соответствуют 7 вертикальным срезам продукта.

---

### Requirements Coverage Validation ✅

**Functional Requirements Coverage (53 / 53):**
- `FR1–FR7` (лендинг, единый аккаунт, VK/Яндекс/Telegram/Email OTP, подтверждение почты кодом, 152-ФЗ) → `identity/` + `web_embed/` + `ProfileSettings.vue`.
- `FR8–FR15` (витрина `/@slug`, 4 формата, предоплаты, фото, OpenGraph, тумблер индексации) → `showcase/` + `s3/` + `web_embed/`.
- `FR16–FR20` (размеченные QR, бессрочное закрепление источника в CRM, PNG/SVG/PDF) → `qr/` + `export/qr_renderer.rs` + `useQrSource.ts`.
- `FR21–FR29` (заявки, самовывоз с контактом/графиком, СДЭК/Почта с оплатой при получении, раздельные циклы `item`/`service`, передача с трек-номером, ручная предоплата и доплата, SSE) → `orders/` + `realtime/` + `sse.rs`.
- `FR30–FR36` (изолированная CRM, склейка офлайн-клиентов, заметки, экспорт CSV/XLSX) → `crm/` + `export/csv_xlsx.rs`.
- `FR37–FR42` (локальный бонусный баланс, журнал `bonus_ledger`, кабинет «Мои мастера») → `crm/` + `ClientMasters.vue`.
- `FR43–FR48` (анонсы, лимиты, отписка в 1 клик, подключение ботов Telegram/ВК/MAX, OTP Email, Push) → `messaging/` + `webhooks.rs` + `workers/`.
- `FR49–FR53` (панель оператора, удаление ПДн по 152-ФЗ, агент-готовое API с `scopes` и аудит-логом) → `operator/` + `identity/api_tokens` + `utoipa`.

**Non-Functional Requirements Coverage (22 / 22):**
- Производительность (`NFR1–NFR5`): вшитая статика с Brotli/gzip, самохостинг шрифтов, `window.__INITIAL_STATE__`, нативный WebP ≤ 300 КБ, SSE ≤ 200 мс, потоковый CSV/XLSX.
- Безопасность и 152-ФЗ (`NFR6–NFR11`): TLS в Nginx, `MasterScope` + `WHERE master_id = $1`, РФ PostgreSQL и S3, удаление ПДн ≤ 60 сек с `consent_audit_log`, `tower_governor`, запрет ПДн в логах, скоупированные API-токены.
- Надёжность и масштаб (`NFR12–NFR18`): `systemd` + `/healthz` + `/metrics`, буфер SSE `Last-Event-ID`, независимые очереди `jobs` с backoff, ежедневный `pg_dump` в S3 РФ, запас > 1 000 мастеров на одном бинарнике.
- Доступность и интеграции (`NFR19–NFR22`): дизайн-система `DESIGN.md` (WCAG AA), устойчивость OAuth/QR в WebView, OpenAPI 3.1 (`utoipa`), QR уровня M/Q (`qrcode`).

---

### Gap Analysis Results & Mitigations

**Critical Gaps:** не обнаружено.

**Important Clarifications (учтены для первой истории реализации):**
1. **Бинарная совместимость `glibc` между GitHub Actions и сервером РФ:** в `release.yml` собирать бинарник либо на раннере с той же версией Ubuntu, что на VPS, либо в статический таргет `x86_64-unknown-linux-musl` (`tls-rustls` уже выбран в `sqlx` и `reqwest`).
2. **Устойчивость SSE к рестарту бинарника:** хранить последние 24 часа лёгких SSE-конвертов в таблице `realtime_events` (с фоновой очисткой), чтобы `Last-Event-ID` без потерь досылал события даже при перезапуске службы через Semaphore.
3. **Неблокирующая обработка фото и лимиты Nginx:** перекодировку изображений в WebP выполнять в `tokio::task::spawn_blocking`, а в `deploy/nginx/master-platform.conf` явно задать `client_max_body_size 15m;`.

---

### Architecture Completeness Checklist

**✅ Requirements Analysis**
- [x] Проанализированы все 53 FR и 22 NFR, `PRODUCT.md`, `DESIGN.md` и утверждённый прототип
- [x] Оценены масштаб, сложность и технические ограничения серверов РФ
- [x] Выделены сквозные аспекты (тенантная изоляция, 152-ФЗ, идемпотентность, WebView, API-first)

**✅ Architectural Decisions**
- [x] Все критические решения и версии крейтов/БД проверены и зафиксированы
- [x] Закреплена чистая архитектура 4 крейтов (Ports & Adapters) и 7 вертикальных срезов
- [x] Определены Nginx, PostgreSQL, S3 РФ, SSE и деплой GitHub Actions → Semaphore

**✅ Implementation Patterns**
- [x] Зафиксированы правила именования, форматы API/ошибок, SSE и Transactional Outbox
- [x] Зафиксирована строгая дисциплина миграций `sqlx` (последовательность, неизменяемость, Expand-and-Contract)

**✅ Project Structure**
- [x] Описано полное дерево репозитория, границы слоёв и маппинг всех FR на модули

---

### Architecture Readiness Assessment

**Overall Status:** READY FOR IMPLEMENTATION
**Confidence Level:** High

**Key Strengths:**
- Единый нативный Rust-бинарник со вшитым Vue 3: минимальное потребление RAM, мгновенный старт, ноль сборки на боевых и дев-серверах.
- Физический контроль чистой архитектуры компилятором Rust через Cargo workspace.
- Сквозная типобезопасность от SQL (`sqlx`) через OpenAPI (`utoipa`) до TypeScript-фронтенда (`openapi-typescript`).

**First Implementation Priority:**
Инициализация Cargo workspace (`crates/domain`, `crates/application`, `crates/infrastructure`, `crates/server`), перенос прототипа `app/` в `web/` (TypeScript + Vue Router + Pinia + самохостинг шрифтов), базовые миграции PostgreSQL и настройка `.github/workflows/ci.yml` + `release.yml` с колбэком в Semaphore.
