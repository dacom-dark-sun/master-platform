-- E03: Личная витрина мастера (/@slug), каталог позиций и медиафайлы

CREATE TABLE IF NOT EXISTS masters (
    id UUID PRIMARY KEY,
    user_id UUID NOT NULL UNIQUE REFERENCES users(id) ON DELETE CASCADE,
    slug TEXT NOT NULL UNIQUE,
    display_name TEXT NOT NULL,
    specialty TEXT NOT NULL DEFAULT '',
    bio TEXT NOT NULL DEFAULT '',
    city TEXT NOT NULL DEFAULT '',
    avatar_url TEXT,
    is_indexed BOOLEAN NOT NULL DEFAULT TRUE,
    is_published BOOLEAN NOT NULL DEFAULT TRUE,
    is_blocked BOOLEAN NOT NULL DEFAULT FALSE,
    payment_sbp_phone TEXT,
    payment_card_hint TEXT,
    payment_qr_url TEXT,
    payment_link TEXT,
    payment_note TEXT NOT NULL DEFAULT '',
    kopek_hint_enabled BOOLEAN NOT NULL DEFAULT FALSE,
    pickup_enabled BOOLEAN NOT NULL DEFAULT TRUE,
    pickup_address TEXT NOT NULL DEFAULT '',
    pickup_schedule TEXT NOT NULL DEFAULT '',
    pickup_contact TEXT NOT NULL DEFAULT '',
    delivery_cdek_enabled BOOLEAN NOT NULL DEFAULT TRUE,
    delivery_post_enabled BOOLEAN NOT NULL DEFAULT TRUE,
    bonus_enabled BOOLEAN NOT NULL DEFAULT TRUE,
    bonus_welcome_points INT NOT NULL DEFAULT 100 CHECK (bonus_welcome_points >= 0 AND bonus_welcome_points <= 10000),
    bonus_percent INT NOT NULL DEFAULT 5 CHECK (bonus_percent >= 0 AND bonus_percent <= 30),
    bonus_max_redeem_percent INT NOT NULL DEFAULT 30 CHECK (bonus_max_redeem_percent >= 0 AND bonus_max_redeem_percent <= 50),
    require_client_email BOOLEAN NOT NULL DEFAULT FALSE,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE TABLE IF NOT EXISTS catalog_items (
    id UUID PRIMARY KEY,
    master_id UUID NOT NULL REFERENCES masters(id) ON DELETE CASCADE,
    category TEXT NOT NULL CHECK (category IN ('ready', 'custom', 'service', 'workshop')),
    title TEXT NOT NULL,
    description TEXT NOT NULL DEFAULT '',
    price_kopeks BIGINT NOT NULL CHECK (price_kopeks >= 0),
    prepay_mode TEXT NOT NULL DEFAULT 'none' CHECK (prepay_mode IN ('none', 'percent', 'fixed', 'full')),
    prepay_value BIGINT NOT NULL DEFAULT 0 CHECK (prepay_value >= 0),
    duration_label TEXT NOT NULL DEFAULT '',
    photos JSONB NOT NULL DEFAULT '[]'::jsonb,
    is_active BOOLEAN NOT NULL DEFAULT TRUE,
    sort_order INT NOT NULL DEFAULT 0,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE INDEX IF NOT EXISTS idx_catalog_items_master_sort
    ON catalog_items (master_id, is_active, sort_order, created_at DESC);

CREATE TABLE IF NOT EXISTS media_assets (
    id UUID PRIMARY KEY,
    master_id UUID NOT NULL REFERENCES masters(id) ON DELETE CASCADE,
    content_type TEXT NOT NULL,
    size_bytes INT NOT NULL CHECK (size_bytes > 0),
    data BYTEA NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE INDEX IF NOT EXISTS idx_media_assets_master
    ON media_assets (master_id, created_at DESC);
