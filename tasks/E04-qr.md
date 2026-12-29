# E04 — Размеченные QR-коды и бессрочная метка источника

- **Статус:** `done`
- **Покрытие:** `FR16–FR20`, `NFR16`, `NFR22`

## Задачи

- [x] Миграция `20261229223000_qr_codes.sql` (`qr_codes`: код, метка, приветственные баллы, закрепление `uq_qr_codes_single_pinned`, счётчики переходов/клиентов/заказов)
- [x] Слой `domain/qr` + `application/qr` + `infrastructure/postgres/qr` (создание, закрепление, удаление, `403` на чужой `master_id`, учёт сканирований `/q/{code}`)
- [x] Нативный генератор печатных макетов SVG / PNG (600×600) / векторный PDF A6 (`qrcode 0.14`, коррекция Q) в `infrastructure/export/qr_renderer.rs`
- [x] Composable `useQrSource.ts` (`localStorage` + бессрочная first-party cookie `mp_qr_src` без ограничения 30 дней и без термина «атрибуция»)
- [x] Боевой экран `MasterQrCodesPage.vue` (обсидиановая `QrPassCard`, сетка QR, шторки создания и показа/скачивания макетов) + быстрый переход к QR в шапке мобильного `AppShell.vue`
- [x] Интеграционные тесты бессрочного закрепления, `403`-изоляции и валидности SVG/PNG/PDF + Playwright E2E + обновление `docs/architecture-map.md`

## Обязательные аудиты перед закрытием

- [x] **Технический аудит (`opencode-go/deepseek-v4.1-flash`):** `PASS` (2026-12-29, 0 P0 / 0 P1, `/tmp/mp-audits/E04-20261229T222143Z-tech-audit.md`)
- [x] **Визуальный аудит (субагент `reviewer` по скриншотам CI):** `PASS` (2026-12-29, CI `52628714818`, 0 P0 / 0 P1, `E04 Visual Design Auditor v4`)

## Журнал выполнения

- `2026-12-29` — Реализован срез `qr` (миграция `20261229223000_qr_codes.sql`, `domain/qr`, `application/qr`, `PgQrRepo`, `NativeQrRenderer` SVG/PNG/PDF, `routes/qr`, `/q/{code}`, `useQrSource.ts`, `qrStore.ts`, `MasterQrCodesPage.vue`).
- `2026-12-29` — Tech Audit (`deepseek-v4.1-flash`): `PASS` после перевода `QrRepo` на строго тенантный `find_by_id_for_master` и сброса `qrStore` при выходе.
- `2026-12-29` — Visual Audit (`reviewer` v4, CI `52628714818`): `PASS` — 44px зоны нажатия, выравнивание «Удалить» справа на закреплённых мобильных карточках, обсидиановая `QrPassCard` и чистая сетка без повторения форматов.
