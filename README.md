# Платформа мастеров (`master-platform`)

Бесплатная инструментальная веб-платформа для частных мастеров-мультиинструменталов и их клиентов: личная мобильная витрина (`/@slug`), размеченные QR-коды с бессрочной меткой источника, структурированные заявки и ручная прямая оплата, изолированная CRM со свободным экспортом CSV/XLSX, локальный бонусный баланс и кабинет клиента «Мои мастера».

- **Боевой / тестовый домен:** `https://мастера.цифровой-кооператив.рф` (`xn--80aao0aweh.xn----8sbecnpeek0bbdaogk9aw0b.xn--p1ai`, узел `app-1`)
- **Репозиторий:** `https://github.com/dacom-dark-sun/master-platform`
- **Стек:** Единый компилируемый бинарник на **Rust** (`axum 0.8.9`, `sqlx 0.9.1`, `utoipa 6.0.0`, `rust-embed 8.14.0`) + встроенный фронтенд **Vue 3 + TypeScript + Vite PWA** + **PostgreSQL 17/18** + **Nginx** + **GitHub Actions → Semaphore**.

## Ключевые документы

| Документ | Назначение |
| :--- | :--- |
| [AGENTS.md](AGENTS.md) | Строгие правила работы, архитектурные храповики и каноны |
| [PRODUCT.md](PRODUCT.md) | Продуктовые границы, аудитория, принципы MVP |
| [DESIGN.md](DESIGN.md) | Дизайн-система «Хрусталь и Нефрит» и токены |
| [_bmad-output/planning-artifacts/prd.md](_bmad-output/planning-artifacts/prd.md) | Полный PRD (53 FR, 24 NFR) |
| [_bmad-output/planning-artifacts/architecture.md](_bmad-output/planning-artifacts/architecture.md) | Техническая архитектура, схема БД, деплой и валидация |
| [docs/architecture-map.md](docs/architecture-map.md) | Живая карта срезов, таблиц, событий SSE и ENV |
| [tasks/README.md](tasks/README.md) | Реестр эпиков `E01`–`E09` и текущий прогресс |

## Протокол автономного продолжения (Resume Protocol)

Если сессия агента сбросилась или началась заново, выполняй строго этот порядок без повторного проектирования:

1. Прочитай `AGENTS.md` и `tasks/README.md`.
2. Найди первый эпик со статусом `in_progress` (или следующий `todo`) и открой его файл `tasks/E0X-*.md`.
3. Сверься с последними коммитами (`git log -n 5 --oneline`) и последним статусом GitHub Actions (`gh run list -R dacom-dark-sun/master-platform -L 5`).
4. Выполняй незакрытые чекбоксы активного эпика:
   - реализуй слой `domain` → `application` → `infrastructure` → `server` → `web`;
   - обнови `docs/architecture-map.md` (и при необходимости `docs/decisions/`);
   - проверь локально `bash scripts/check-arch-gates.sh`;
   - закоммить и запушь в `main` (или рабочую ветку) по HTTPS (`git push origin main`).
5. Дождись завершения CI на GitHub Actions (`gh run watch`), скачай артефакты скриншотов Playwright (`gh run download <run-id> -n playwright-screenshots -D /tmp/mp-shots`).
6. **Проведи обязательный двойной аудит с чистым контекстом (правило `AGENTS.md` §5):**
   - Технический аудит: `bash scripts/audit-code.sh E0X` (модель `opencode-go/deepseek-v4.1-flash`, чистый контекст).
   - Визуальный аудит: отдельный субагент `reviewer` проверяет скачанные скриншоты против `DESIGN.md`.
   - При замечаниях — исправь, запушь и повтори аудит до вердикта `PASS`.
7. Отметь выполненные пункты и вердикты аудита в `tasks/E0X-*.md` и обнови статус эпика в `tasks/README.md`, затем переходи к следующему эпику.
8. Для финального релиза поставь тег `v0.1.0` (или `v0.X.Y`) — `release.yml` соберёт единый бинарник со вшитым `web/dist`, опубликует GitHub Release + `SHA256SUMS` и отправит колбэк в Semaphore на узел `app-1`.

## Быстрая проверка локально

```bash
# Проверка архитектурных храповиков и последовательности миграций
bash scripts/check-arch-gates.sh

# Статус последних запусков CI/Release на GitHub Actions
gh run list -R dacom-dark-sun/master-platform -L 10
```
