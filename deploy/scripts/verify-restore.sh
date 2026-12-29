#!/usr/bin/env bash
# Еженедельная автоматическая проверка восстановления PostgreSQL из последнего бэкапа (NFR15, RTO <= 4 ч).
# Разворачивает свежий .sql.gz во временную БД master_platform_restore_check, проверяет таблицу миграций и удаляет временную БД.
set -euo pipefail

BACKUP_DIR="${BACKUP_DIR:-/opt/master-platform/backups}"
PG_CONTAINER="${PG_CONTAINER:-master-platform-pg}"
PG_USER="${PG_USER:-master_platform}"
CHECK_DB="master_platform_restore_check"

LATEST="$(ls -1t "${BACKUP_DIR}"/master-platform-*.sql.gz 2>/dev/null | head -n 1 || true)"
if [[ -z "$LATEST" ]]; then
  echo "FAIL: no backup archive found in ${BACKUP_DIR}" >&2
  exit 1
fi

START_TS="$(date +%s)"
cleanup() {
  docker exec "$PG_CONTAINER" psql -U "$PG_USER" -d postgres -c "DROP DATABASE IF EXISTS ${CHECK_DB};" >/dev/null 2>&1 || true
}
trap cleanup EXIT

gzip -t "$LATEST"
docker exec "$PG_CONTAINER" psql -U "$PG_USER" -d postgres -c "DROP DATABASE IF EXISTS ${CHECK_DB};" >/dev/null
docker exec "$PG_CONTAINER" psql -U "$PG_USER" -d postgres -c "CREATE DATABASE ${CHECK_DB};" >/dev/null
zcat "$LATEST" | docker exec -i "$PG_CONTAINER" psql -v ON_ERROR_STOP=1 -U "$PG_USER" -d "$CHECK_DB" >/dev/null
MIG_COUNT="$(docker exec "$PG_CONTAINER" psql -tAc "SELECT count(*) FROM _sqlx_migrations WHERE success = true;" -U "$PG_USER" -d "$CHECK_DB")"
ELAPSED="$(( $(date +%s) - START_TS ))"
MAX_RTO_SECONDS="${MAX_RTO_SECONDS:-14400}"

if [[ "${MIG_COUNT:-0}" -lt 1 ]]; then
  echo "FAIL: restored database has no applied _sqlx_migrations" >&2
  exit 1
fi

if [[ "$ELAPSED" -gt "$MAX_RTO_SECONDS" ]]; then
  echo "FAIL: restore elapsed ${ELAPSED}s exceeds RTO limit ${MAX_RTO_SECONDS}s (NFR15)" >&2
  exit 1
fi

echo "OK: restore drill passed in ${ELAPSED}s (RTO<=${MAX_RTO_SECONDS}s, archive=$(basename "$LATEST"), migrations=${MIG_COUNT})"
