# E05 — Заявки, жизненный цикл заказов, передача и SSE

- **Статус:** `done`
- **Покрытие:** `FR21–FR29`, `NFR2`, `NFR3`, `NFR13`

## Задачи

- [x] Миграции `20261229230000_orders_realtime.sql` (`orders`, `realtime_events`) и `20261229231000_orders_attachments.sql` (`reference_photos`, `payment_receipt_url`, БД-инварианты `paid_kopeks <= total_kopeks`, `prepay_kopeks <= total_kopeks`)
- [x] Доменная сущность `Order` с раздельными машинами состояний `item` (`Заявка → Оплата → В работе → Передача → Выдан`) и `service` (`Заявка → Подтверждён → Проведён`), уникальной копеечной подсказкой (FR23), оптимистичной блокировкой (`updated_at`), идемпотентным подтверждением оплаты (`expected_paid_kopeks`) и защитой отмены оплаченного заказа клиентом
- [x] Use cases `application/orders`: заявка (самовывоз с адресом/графиком или СДЭК/Почта с оплатой при получении и полем адреса, фото-референсы FR21), «Я оплатил» с опциональным чеком (FR26), подтверждение предоплаты и доплаты (в т.ч. после выдачи — FR27), «Готов — оповестить клиента» (самовывоз/трек-номер), завершение, отмена и фильтры FR28 (статус, оплата, поиск, сумма, даты)
- [x] SSE-эндпоинт `GET /api/v1/events/stream` (`axum::response::Sse`, heartbeat 20 сек, `Last-Event-ID` за 24 ч, `X-Accel-Buffering: no`, без сжатия) + `realtimeStore.ts`
- [x] Боевые экраны `MasterOrdersPage.vue`, `ClientOrdersPage.vue`, `OrderStepper.vue` и шторка оформления заказа на `PublicStorefrontPage.vue` с живыми обновлениями без перезагрузки
- [x] Интеграционные тесты переходов, идемпотентности, `403`-изоляции и SSE + Playwright E2E + обновление `docs/architecture-map.md`

## Обязательные аудиты перед закрытием

- [x] **Технический аудит (`opencode-go/deepseek-v4.1-flash`):** `PASS` (2026-12-29, 0 P0 / 0 P1, `/tmp/mp-audits/E05-20261229T231619Z-tech-audit.md`)
- [x] **Визуальный аудит (субагент `reviewer` по скриншотам CI):** `PASS` (2026-12-29, CI `52635413344`, 0 P0 / 0 P1, `E05 Visual Design Auditor v4`)

## Журнал выполнения

- `2026-12-29` — Реализован срез `orders` + шина `realtime` (`PgRealtimeEventBus`, SSE `/api/v1/events/stream`, `OrderStepper`, `MasterOrdersPage`, `ClientOrdersPage`, шторка заявки на `/@slug`).
- `2026-12-29` — Tech Audit (`deepseek-v4.1-flash` v5): `PASS` после добавления оптимистичной блокировки, `expected_paid_kopeks`, стабильного `Idempotency-Key`, проверки владельца QR, фото-референсов/чека и удаления cross-tenant `exists_by_id`.
- `2026-12-29` — Visual Audit (`reviewer` v4, CI `52635413344`): `PASS` — 0 P0 / 0 P1 across all 8 order screenshots (390px + 1280px, светлая и тёмная темы).
