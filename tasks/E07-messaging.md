# E07 — Каналы уведомлений, боты, очередь `jobs` и анонсы

- **Статус:** `done`
- **Покрытие:** `FR43–FR48`, `NFR14`, `NFR18`

## Задачи

- [x] Миграция `notification_channels`, `channel_bind_tokens`, `client_unsubscribes`, `announcements`, `announcement_deliveries`, `jobs`
- [x] Подключение каналов в Профиле: OTP для Email, генерация 15-минутных deep-link токенов и вебхуки ботов Telegram / ВКонтакте / MAX с constant-time проверкой секрета, VAPID ES256 Web Push (`ring`, защита от SSRF и редиректов, `sw.js`)
- [x] Воркер очереди `jobs` (`FOR UPDATE SKIP LOCKED`, backoff, дедупликация, повторная проверка согласия 152-ФЗ и отписки) в `crates/server/src/workers/jobs_worker.rs`
- [x] Анонсы мастера: сегментация по меткам QR, антиспам-лимит (2/нед под `pg_advisory_xact_lock`), прямой маршрут отписки `GET`/`POST /unsubscribe/{token}` с заголовками RFC 8058 `List-Unsubscribe`
- [x] Боевые экраны `MasterAnnouncementsPage.vue`, `ClientAnnouncementsPage.vue` и блок «Каналы уведомлений» со шторкой подключения бота в `ProfileSettingsPage.vue`
- [x] Тесты очереди, лимитов спама, отписки, вебхуков и VAPID JWT + обновление `docs/architecture-map.md`, `docs/openapi.json` и `web/src/api/schema.d.ts`

## Обязательные аудиты перед закрытием

- [x] **Технический аудит (`opencode-go/deepseek-v4.1-flash`):** `PASS` (раунд 4, `2026-12-30`, 0 P0 / 0 P1, `/tmp/mp-audits/E07-20261230T001409Z-tech-audit.md`)
- [x] **Визуальный аудит (субагент `reviewer` по скриншотам CI):** `PASS` (раунд 3, `2026-12-30`, CI `52644688684`, 0 P0 / 0 P1)

## Журнал закрытия

- **Дата закрытия:** `2026-12-30`
- **Финальный зелёный CI:** `52644688684` (`c0ba3b5`)
- **Tech Audit (`deepseek-v4.1-flash`):** `PASS`
- **Visual Audit (`reviewer`):** `PASS`
