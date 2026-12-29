-- E04: Размеченные QR-коды и бессрочная метка источника

CREATE TABLE IF NOT EXISTS qr_codes (
    id UUID PRIMARY KEY,
    master_id UUID NOT NULL REFERENCES masters(id) ON DELETE CASCADE,
    code TEXT NOT NULL UNIQUE,
    label TEXT NOT NULL,
    welcome_bonus_points INT NOT NULL DEFAULT 0 CHECK (welcome_bonus_points >= 0 AND welcome_bonus_points <= 10000),
    is_pinned BOOLEAN NOT NULL DEFAULT FALSE,
    scans_count BIGINT NOT NULL DEFAULT 0 CHECK (scans_count >= 0),
    clients_count BIGINT NOT NULL DEFAULT 0 CHECK (clients_count >= 0),
    orders_count BIGINT NOT NULL DEFAULT 0 CHECK (orders_count >= 0),
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE INDEX IF NOT EXISTS idx_qr_codes_master
    ON qr_codes (master_id, is_pinned DESC, created_at DESC);

CREATE UNIQUE INDEX IF NOT EXISTS uq_qr_codes_single_pinned
    ON qr_codes (master_id)
    WHERE is_pinned = TRUE;
