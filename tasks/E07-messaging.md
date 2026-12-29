# E07 — Каналы уведомлений, боты, очередь `jobs` и анонсы

- **Статус:** `in_progress`
- **Покрытие:** `FR43–FR48`, `NFR14`, `NFR18`

## Задачи

- [ ] Миграция `notification_channels`, `channel_bind_tokens`, `announcements`, `announcement_deliveries`, `jobs`
- [ ] Подключение каналов в Профиле: OTP для Email, генерация deep-link токенов и вебхуки ботов Telegram / ВКонтакте / MAX, VAPID Web Push (`web-push`)
- [ ] Воркер очереди `jobs` (`FOR UPDATE SKIP LOCKED`, backoff, дедупликация) в `crates/server/src/workers/`
- [ ] Анонсы мастера: сегментация по меткам QR, антиспам-лимит (1–2/нед), прямой маршрут отписки в 1 клик
- [ ] Боевые экраны `MasterBroadcasts.vue`, `ClientAnnouncements.vue` и шторка подключения каналов в `ProfileSettings.vue`
- [ ] Тесты очереди, лимитов спама, отписки и вебхуков + обновление `docs/architecture-map.md`

## Обязательные аудиты перед закрытием

- [ ] **Технический аудит (`opencode-go/deepseek-v4.1-flash`):** `pending`
- [ ] **Визуальный аудит (субагент `reviewer` по скриншотам CI):** `pending`
