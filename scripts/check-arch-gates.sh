#!/usr/bin/env bash
set -euo pipefail

echo "==> [Gate 1] Проверка границ чистой архитектуры (Ports & Adapters)"

# domain не имеет зависимостей от БД, HTTP, почты, S3 и push
if grep -E '^(sqlx|axum|reqwest|lettre|aws-|web-push|tower)' crates/domain/Cargo.toml; then
  echo "FAIL: crates/domain/Cargo.toml содержит запрещённую инфраструктурную зависимость" >&2
  exit 1
fi

# application зависит строго от domain (без sqlx/axum/reqwest/infrastructure)
if grep -E '^(sqlx|axum|reqwest|lettre|aws-|web-push|master-platform-infrastructure)' crates/application/Cargo.toml; then
  echo "FAIL: crates/application/Cargo.toml нарушает границу слоёв" >&2
  exit 1
fi

# HTTP-роуты не импортируют sqlx напрямую
if grep -rn 'sqlx' crates/server/src/http/routes/ 2>/dev/null; then
  echo "FAIL: HTTP-хендлеры в crates/server/src/http/routes/ не вправе импортировать sqlx напрямую" >&2
  exit 1
fi

echo "==> [Gate 2] Проверка строгой последовательности миграций sqlx"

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

# Проверка неизменяемости уже смерженных миграций (если есть origin/main)
if git rev-parse --verify origin/main >/dev/null 2>&1; then
  modified_migs=$(git diff --name-status origin/main...HEAD -- "$MIG_DIR" | awk '$1 != "A" {print $2}')
  if [[ -n "$modified_migs" ]]; then
    echo "FAIL: запрещено редактировать или удалять применённые миграции:" >&2
    echo "$modified_migs" >&2
    exit 1
  fi
fi

echo "==> [Gate 3] Проверка на утечку локальных путей машины в коде и документации"
FORBIDDEN_HOME="/home/""admin"
if grep -rn --exclude="check-arch-gates.sh" "$FORBIDDEN_HOME" crates/ web/src/ deploy/ scripts/ .github/ docs/ tasks/ PRODUCT.md DESIGN.md README.md AGENTS.md 2>/dev/null; then
  echo "FAIL: в коде, деплое или документации обнаружен локальный путь рабочей машины" >&2
  exit 1
fi

echo "==> [Gate 4] Проверка обязательной живой документации"
for req_doc in AGENTS.md PRODUCT.md DESIGN.md README.md docs/architecture-map.md tasks/README.md; do
  if [[ ! -f "$req_doc" ]]; then
    echo "FAIL: отсутствует обязательный документ $req_doc" >&2
    exit 1
  fi
done

echo "PASS: все архитектурные гейты пройдены"
