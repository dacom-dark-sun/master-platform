# E01 — Каркас, чистая архитектура, гейты и CI/CD + деплой на app-1

- **Статус:** `in_progress`
- **Покрытие:** `NFR12`, `NFR15`, `NFR21`, `NFR23`, `NFR24`

## Задачи

- [x] Базовые документы репозитория: `AGENTS.md`, `README.md`, `PRODUCT.md`, `DESIGN.md`, `docs/architecture-map.md`, `docs/decisions/0001-*.md`, `tasks/`
- [x] Проверка и подключение независимого аудитора `opencode-go/deepseek-v4.1-flash` (`scripts/audit-code.sh`)
- [ ] Cargo workspace из 4 крейтов (`crates/domain`, `crates/application`, `crates/infrastructure`, `crates/server`) со стартовой миграцией `sqlx`, `/healthz`, `/metrics`, `/api/v1/openapi.json` и `rust-embed`
- [ ] Боевой фронтенд `web/` (Vue 3 + TypeScript + Vite + Router + Pinia + PWA + токены «Хрусталь и Нефрит»)
- [ ] Скрипт архитектурных храповиков `scripts/check-arch-gates.sh`
- [ ] GitHub Actions: `.github/workflows/ci.yml` (5 гейтов + PostgreSQL + `cargo test` + `vitest` + Playwright скриншоты) и `.github/workflows/release.yml` (единый бинарник + `SHA256SUMS` + колбэк Semaphore)
- [ ] Конфиги деплоя `deploy/nginx/master-platform.conf`, `deploy/systemd/master-platform.service`, `deploy/ansible/deploy.yml`
- [ ] Публичный репозиторий `dacom-dark-sun/master-platform`, первый зелёный CI и первый релизный бинарник
- [ ] DNS `мастера.цифровой-кооператив.рф` → `app-1`, шаблон и интеграция-колбэк в Semaphore, живая проверка `https://мастера.цифровой-кооператив.рф/healthz`

## Обязательные аудиты перед закрытием

- [ ] **Технический аудит (`opencode-go/deepseek-v4.1-flash`):** `pending`
- [ ] **Визуальный аудит (субагент `reviewer` по скриншотам CI):** `pending`
