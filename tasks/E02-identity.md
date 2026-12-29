# E02 — Единый аккаунт, вход (OAuth + Email OTP) и 152-ФЗ

- **Статус:** `done`
- **Покрытие:** `FR1–FR7`, `NFR6`, `NFR8`, `NFR10`, `NFR20`

## Задачи

- [x] Миграции `20261229210500_identity.sql` и `20261229211500_consent_entry_point.sql` (`users`, `auth_identities`, `sessions`, `email_otps`, `consent_audit_log`, `api_tokens`)
- [x] Слой `domain/identity` + `application/identity` (вход OAuth VK/Яндекс/Telegram, атомарная проверка и выдача Email OTP под `pg_advisory_xact_lock`, подтверждение почты кодом, защита от предзахвата неподтверждённым email, фиксация согласий 152-ФЗ с `entry_point`)
- [x] Адаптеры `infrastructure/auth` (VK ID / Яндекс ID OAuth2 с nonce-cookie, Telegram Login HMAC с `photo_url`, SMTP `lettre`, `DEV_SANDBOX=1` для E2E)
- [x] Маршруты `crates/server/src/http/routes/auth.rs`, экстракторы `AuthUser` (с проверкой scopes API-токенов), `MasterScope`, `OperatorScope`, 3-бакетный per-IP `IpRateLimiter` по доверенному `X-Real-IP` от Nginx
- [x] Главная страница-лендинг `/` (`LandingPage.vue`), страница входа `/login` (`LoginPage.vue`) с явными чекбоксами 152-ФЗ и личный кабинет `/app` (`AccountHomePage.vue`)
- [x] Интеграционные тесты авторизации, OTP, rate-limit, OAuth nonce и согласий 152-ФЗ + обновление `docs/architecture-map.md`

## Обязательные аудиты перед закрытием

- [x] **Технический аудит (`opencode-go/deepseek-v4.1-flash`):** `PASS` (`2026-12-29`, CI `52620129911`, 0 P0 / 0 P1 после 6 итераций, отчёт `E02-20261229T214324Z-tech-audit.md`)
- [x] **Визуальный аудит (субагент `reviewer` по скриншотам CI):** `PASS` (`2026-12-29`, CI `52618011806`, 0 P0 / 0 P1 по всем 12 скриншотам 390px и 1280px в светлой и тёмной темах)
