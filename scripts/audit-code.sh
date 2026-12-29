#!/usr/bin/env bash
set -euo pipefail

EPIC_ID="${1:-E01}"
BASE_REF="${2:-HEAD~1}"
OUT_DIR="/tmp/mp-audits"
mkdir -p "$OUT_DIR"

STAMP="$(date -u +%Y%m%dT%H%M%SZ)"
DIFF_FILE="/tmp/mp-audit-${EPIC_ID}-${STAMP}.diff"
REPORT_FILE="${OUT_DIR}/${EPIC_ID}-${STAMP}-tech-audit.md"

EMPTY_TREE="4b825dc642cb6eb9a060e54bf8d69288fbee4904"
PATHS=(Cargo.toml .env.example README.md crates/ web/package.json web/pnpm-workspace.yaml web/tsconfig.json web/playwright.config.ts web/index.html web/vite.config.ts web/public/ web/src/ web/e2e/ deploy/ scripts/ .github/ docs/architecture-map.md docs/openapi.json docs/decisions/ ':!*lock*')

if git rev-parse --verify "$BASE_REF" >/dev/null 2>&1; then
  git diff "${BASE_REF}..HEAD" -- "${PATHS[@]}" > "$DIFF_FILE"
elif git rev-parse --verify HEAD >/dev/null 2>&1; then
  git diff "${EMPTY_TREE}..HEAD" -- "${PATHS[@]}" > "$DIFF_FILE"
else
  git status --short > "$DIFF_FILE"
fi

PROMPT="Ты независимый строгий технический аудитор проекта master-platform (Rust Axum + SQLx + Vue 3).
Прочитай AGENTS.md и приложенный diff для эпика ${EPIC_ID}.
Ограничение скорости: НЕ запускай тяжёлые сборки, тесты, Cargo.lock или поиск по системе; сделай не более 5 точечных чтений файлов при необходимости — вся база изменений уже в приложенном diff.
Оценивай строго в рамках заявленного объёма эпика ${EPIC_ID} (не требуй фичи будущих эпиков).
Проверь по 7 пунктам:
1. Границы чистой архитектуры (domain без внешних драйверов, application зависит только от domain, routes без sqlx).
2. Изоляция тенантов (master_id на каждом запросе CRM/заказов/QR/экспорта, 403 на чужие данные — для эпиков с данными).
3. Безопасность и 152-ФЗ (отсутствие ПДн, токенов и OTP в логах, rate-limiting, защита от SQLi/XSS).
4. Целостность данных (деньги только в *_kopeks BIGINT, идемпотентность, транзакции bonus_ledger).
5. Последовательность и неизменяемость миграций sqlx (UTC-префиксы, Expand-and-Contract).
6. Граничные случаи, обработка ошибок (ApiError) и соответствие задачам эпика ${EPIC_ID}.
7. Живая документация (соответствие docs/architecture-map.md и .env.example).

Выдай короткий структурированный отчёт на русском:
- Блокеры (P0)
- Важные замечания (P1)
- Мелкие улучшения (P2)
- Итоговый вердикт в последней строке: строго VERDICT: PASS (если P0 и P1 отсутствуют) или VERDICT: FAIL."

timeout 360 opencode run --archived -m opencode-go/deepseek-v4.1-flash \
  -f AGENTS.md \
  -f "$DIFF_FILE" \
  "$PROMPT" | tee "$REPORT_FILE"

rm -f "$DIFF_FILE"
echo "Отчёт сохранён: $REPORT_FILE"
