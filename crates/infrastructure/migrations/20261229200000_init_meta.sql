-- Стартовая миграция E01: служебная таблица метаданных для проверки конвейера sqlx.
CREATE TABLE IF NOT EXISTS platform_meta (
    key TEXT PRIMARY KEY,
    value TEXT NOT NULL,
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

INSERT INTO platform_meta (key, value)
VALUES ('schema_initialized', 'true')
ON CONFLICT (key) DO NOTHING;
