#!/usr/bin/env bash
set -euo pipefail

echo "==> [Gate 1/5] Проверка границ чистой архитектуры (Ports & Adapters)"

if grep -E '^(sqlx|axum|reqwest|lettre|aws-|web-push|tower)' crates/domain/Cargo.toml; then
  echo "FAIL: crates/domain/Cargo.toml содержит запрещённую инфраструктурную зависимость" >&2
  exit 1
fi

if grep -E '^(sqlx|axum|reqwest|lettre|aws-|web-push|master-platform-infrastructure)' crates/application/Cargo.toml; then
  echo "FAIL: crates/application/Cargo.toml нарушает границу слоёв" >&2
  exit 1
fi

if grep -rn 'sqlx' crates/server/src/http/routes/ 2>/dev/null; then
  echo "FAIL: HTTP-хендлеры в crates/server/src/http/routes/ не вправе импортировать sqlx напрямую" >&2
  exit 1
fi

echo "==> [Gate 2/5] Проверка строгой последовательности и неизменяемости миграций sqlx"

MIG_DIR="crates/infrastructure/migrations"
prev=""
for f in $(find "$MIG_DIR" -maxdepth 1 -name '*.sql' -printf '%f\n' | sort); do
  if [[ ! "$f" =~ ^[0-9]{14}_[a-z0-9_]+\.sql$ ]]; then
    echo "FAIL: некорректное имя миграции '$f' (ожидается YYYYMMDDHHMMSS_snake_name.sql)" >&2
    exit 1
  fi
  ts="${f%%_*}"
  if [[ -n "$prev" && ! "$ts" > "$prev" ]]; then
    echo "FAIL: нарушение монотонной последовательности миграций: $prev -> $ts ($f)" >&2
    exit 1
  fi
  prev="$ts"
done

if grep -rniE '\b(FLOAT|DOUBLE PRECISION|REAL)\b' "$MIG_DIR"/*.sql 2>/dev/null; then
  echo "FAIL: запрещены типы с плавающей точкой в миграциях PostgreSQL; используйте *_kopeks BIGINT" >&2
  exit 1
fi

BASE_COMMIT=""
if git rev-parse --verify origin/main >/dev/null 2>&1; then
  HEAD_SHA="$(git rev-parse HEAD)"
  ORIGIN_SHA="$(git rev-parse origin/main)"
  if [[ "$HEAD_SHA" != "$ORIGIN_SHA" ]]; then
    BASE_COMMIT="origin/main...HEAD"
  elif git rev-parse --verify HEAD~1 >/dev/null 2>&1; then
    BASE_COMMIT="HEAD~1..HEAD"
  fi
fi

if [[ -n "$BASE_COMMIT" ]]; then
  modified_migs=$(git diff --name-status "$BASE_COMMIT" -- "$MIG_DIR" | awk '$1 != "A" {print $2}')
  if [[ -n "$modified_migs" ]]; then
    echo "FAIL: запрещено редактировать или удалять применённые миграции:" >&2
    echo "$modified_migs" >&2
    exit 1
  fi
fi

echo "==> [Gate 3/5] Проверка контракта API <-> Frontend и чистоты от локальных путей"

if [[ ! -f "web/src/api/client.ts" || ! -f "web/src/api/types.ts" || ! -f "web/src/api/schema.d.ts" || ! -f "docs/openapi.json" || ! -f "crates/server/src/bin/export_openapi.rs" ]]; then
  echo "FAIL: отсутствует сгенерированный OpenAPI-контракт (docs/openapi.json, web/src/api/schema.d.ts) или API-клиент" >&2
  exit 1
fi

if [[ ! -f "web/pnpm-lock.yaml" || ! -f "Cargo.lock" ]]; then
  echo "FAIL: отсутствуют lockfile-файлы (web/pnpm-lock.yaml и Cargo.lock) для воспроизводимой сборки" >&2
  exit 1
fi

if ! grep -q '/api/v1/openapi.json' crates/server/src/http/mod.rs; then
  echo "FAIL: отсутствует маршрут /api/v1/openapi.json в crates/server/src/http/mod.rs" >&2
  exit 1
fi

FORBIDDEN_HOME="/home/""admin"
if grep -rn --exclude="check-arch-gates.sh" "$FORBIDDEN_HOME" crates/ web/src/ deploy/ scripts/ .github/ docs/ tasks/ PRODUCT.md DESIGN.md README.md AGENTS.md 2>/dev/null; then
  echo "FAIL: в коде, деплое или документации обнаружен локальный путь рабочей машины" >&2
  exit 1
fi

echo "==> [Gate 4/5] Проверка безопасности, 152-ФЗ (ПДн в логах) и пагинации"

if grep -rnE 'tracing::(trace|debug|info|warn|error)!\([^)]*\b(phone|email|otp|password|token|cookie|address|fio)\s*=' crates/ 2>/dev/null; then
  echo "FAIL: обнаружено прямое логирование потенциальных ПДн или секретов в tracing" >&2
  exit 1
fi

if grep -rniE '\bOFFSET\s+\$[0-9]+' crates/infrastructure/src/postgres/ 2>/dev/null; then
  echo "FAIL: запрещена OFFSET-пагинация в PostgreSQL-репозиториях; используйте cursor-пагинацию" >&2
  exit 1
fi

echo "==> [Gate 5/5] Проверка живой документации и синхронности .env.example"

for req_doc in AGENTS.md PRODUCT.md DESIGN.md README.md docs/architecture-map.md tasks/README.md .env.example deploy/scripts/backup-postgres.sh; do
  if [[ ! -f "$req_doc" ]]; then
    echo "FAIL: отсутствует обязательный файл $req_doc" >&2
    exit 1
  fi
done

while IFS= read -r env_key; do
  [[ -z "$env_key" ]] && continue
  if ! grep -q "\`${env_key}\`" docs/architecture-map.md; then
    echo "FAIL: переменная ${env_key} из .env.example не задокументирована в docs/architecture-map.md" >&2
    exit 1
  fi
done < <(grep -E '^[A-Z][A-Z0-9_]+=' .env.example | cut -d= -f1)

echo "PASS: все 5 архитектурных гейтов пройдены"
