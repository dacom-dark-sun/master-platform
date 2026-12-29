# E02 — Единый аккаунт, вход (OAuth + Email OTP) и 152-ФЗ

- **Статус:** `todo`
- **Покрытие:** `FR1–FR7`, `NFR6`, `NFR8`, `NFR10`, `NFR20`

## Задачи

- [ ] Миграция `users`, `auth_identities`, `sessions`, `email_otps`, `consent_audit_log`
- [ ] Слой `domain/identity` + `application/identity` (вход OAuth, запрос и проверка Email OTP, подтверждение почты кодом, фиксация согласий 152-ФЗ)
- [ ] Адаптеры `infrastructure/auth` (VK ID, Яндекс ID, Telegram Login, SMTP `lettre`, dev/sandbox режим для E2E)
- [ ] Маршруты `crates/server/src/http/routes/auth.rs`, экстракторы `AuthUser` / `MasterScope`, `tower_governor` rate-limiting
- [ ] Главная страница-лендинг `/` (`LandingPage.vue`) с серверными OpenGraph-метаданными и формой входа / Email OTP
- [ ] Интеграционные тесты авторизации, OTP, rate-limit и согласий 152-ФЗ + обновление `docs/architecture-map.md`

## Обязательные аудиты перед закрытием

- [ ] **Технический аудит (`opencode-go/deepseek-v4.1-flash`):** `pending`
- [ ] **Визуальный аудит (субагент `reviewer` по скриншотам CI):** `pending`
