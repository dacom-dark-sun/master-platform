# E03 — Личная витрина мастера (`/@slug`), медиа и SEO

- **Статус:** `done`
- **Покрытие:** `FR8–FR15`, `NFR1`, `NFR4`, `NFR19`

## Задачи

- [x] Миграция `20261229220000_showcase.sql` (`masters`, `catalog_items` с суммами строго в `price_kopeks BIGINT`, `media_assets`, настройки оплаты, самовывоза, СДЭК/Почты, бонусов и поисковой индексации)
- [x] Слой `domain/showcase` + `application/showcase` (CRUD витрины и 4 категорий позиций с проверяемой предоплатой без переполнения `i128`, валидация `Slug` и зарезервированных адресов, строгая тенантная изоляция `403` на чужой `master_id`)
- [x] Адаптер `infrastructure/s3` (`NativeImageProcessor` в `spawn_blocking` с `Limits` против decompression bomb и сжатием WebP/JPEG ≤ 300 КБ + `HybridMediaStorage` с S3 SigV4 и fallback в `media_assets`)
- [x] Серверная инъекция OpenGraph, `noindex` и JSON `<script id="mp-initial-state" type="application/json">` (совместимого с CSP `script-src 'self'`) в `web_embed` для `/@slug`
- [x] Боевые экраны `AppShell.vue` (5 разделов мастера + 3 клиента), `MasterShowcasePage.vue`, `PublicStorefrontPage.vue`, `ProfileSettingsPage.vue` на реальном API
- [x] Интеграционные тесты PostgreSQL (включая `403` на чужую позицию), Playwright E2E и 12 скриншотов витрины/профиля/витрины клиента (390px/1280px, светлая/тёмная) + обновление `docs/architecture-map.md`

## Обязательные аудиты перед закрытием

- [x] **Технический аудит (`opencode-go/deepseek-v4.1-flash`):** `PASS` (`2026-12-29`, CI `52623283102`, 0 P0 / 0 P1 после 2 итераций, отчёт `E03-20261229T220230Z-tech-audit.md`)
- [x] **Визуальный аудит (субагент `reviewer` по скриншотам CI):** `PASS` (`2026-12-29`, CI `52624262144`, 0 P0 / 0 P1 по всем 12 скриншотам 390px и 1280px в светлой и тёмной темах)
