#!/usr/bin/env bash
# Ежедневное резервное копирование PostgreSQL (NFR15):
# атомарный сжатый дамп + проверка целостности gzip + хранение 14 дней + опциональная выгрузка в S3 РФ.
set -euo pipefail
umask 077

if [[ -f /opt/master-platform/app.env ]]; then
  set -a
  # shellcheck disable=SC1091
  . /opt/master-platform/app.env
  set +a
elif [[ -f /etc/master-platform.env ]]; then
  set -a
  # shellcheck disable=SC1091
  . /etc/master-platform.env
  set +a
fi

BACKUP_DIR="${BACKUP_DIR:-/opt/master-platform/backups}"
RETENTION_DAYS="${RETENTION_DAYS:-14}"
PG_CONTAINER="${PG_CONTAINER:-master-platform-pg}"
PG_USER="${PG_USER:-master_platform}"
PG_DB="${PG_DB:-master_platform}"

mkdir -p "$BACKUP_DIR"
STAMP="$(date -u +%Y%m%dT%H%M%SZ)"
OUT_FILE="${BACKUP_DIR}/master-platform-${STAMP}.sql.gz"
TMP_FILE="${OUT_FILE}.tmp"
trap 'rm -f "$TMP_FILE"' EXIT

if command -v docker >/dev/null 2>&1 && docker ps -q --filter "name=^/${PG_CONTAINER}$" | grep -q .; then
  docker exec "$PG_CONTAINER" pg_dump -U "$PG_USER" -d "$PG_DB" | gzip -9 > "$TMP_FILE"
else
  pg_dump "${DATABASE_URL:?DATABASE_URL is required}" | gzip -9 > "$TMP_FILE"
fi

# Проверка целостности архива до финального переименования.
gzip -t "$TMP_FILE"
mv -f "$TMP_FILE" "$OUT_FILE"

if [[ -n "${BACKUP_S3_URI:-}" ]] && command -v aws >/dev/null 2>&1; then
  aws s3 cp "$OUT_FILE" "${BACKUP_S3_URI%/}/$(basename "$OUT_FILE")" \
    ${S3_ENDPOINT:+--endpoint-url "$S3_ENDPOINT"}
fi

find "$BACKUP_DIR" -maxdepth 1 -name 'master-platform-*.sql.gz' -mtime +"$RETENTION_DAYS" -delete
echo "OK: backup created and verified: ${OUT_FILE}"
