-- E05: Заказы (item + service state machines) и шина SSE realtime_events (Last-Event-ID 24h)

CREATE TABLE IF NOT EXISTS orders (
    id UUID PRIMARY KEY,
    order_number TEXT NOT NULL UNIQUE,
    master_id UUID NOT NULL REFERENCES masters(id) ON DELETE CASCADE,
    client_user_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    client_display_name TEXT NOT NULL,
    catalog_item_id UUID REFERENCES catalog_items(id) ON DELETE SET NULL,
    item_title TEXT NOT NULL,
    item_category TEXT NOT NULL CHECK (item_category IN ('ready', 'custom', 'service', 'workshop')),
    item_kind TEXT NOT NULL CHECK (item_kind IN ('item', 'service')),
    status TEXT NOT NULL CHECK (
        status IN (
            'new',
            'awaiting_payment',
            'paid_prepay',
            'in_progress',
            'ready_handover',
            'confirmed',
            'completed',
            'cancelled'
        )
    ),
    total_kopeks BIGINT NOT NULL CHECK (total_kopeks >= 0),
    prepay_kopeks BIGINT NOT NULL DEFAULT 0 CHECK (prepay_kopeks >= 0),
    paid_kopeks BIGINT NOT NULL DEFAULT 0 CHECK (paid_kopeks >= 0),
    kopek_hint INT NOT NULL DEFAULT 0 CHECK (kopek_hint >= 0 AND kopek_hint <= 99),
    bonus_used_points INT NOT NULL DEFAULT 0 CHECK (bonus_used_points >= 0),
    client_marked_paid BOOLEAN NOT NULL DEFAULT FALSE,
    client_paid_at TIMESTAMPTZ,
    delivery_method TEXT NOT NULL CHECK (delivery_method IN ('pickup', 'cdek', 'post')),
    delivery_address TEXT NOT NULL DEFAULT '',
    delivery_tracking_number TEXT NOT NULL DEFAULT '',
    pickup_note TEXT NOT NULL DEFAULT '',
    client_comment TEXT NOT NULL DEFAULT '',
    handover_note TEXT NOT NULL DEFAULT '',
    source_qr_code TEXT,
    idempotency_key TEXT,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE UNIQUE INDEX IF NOT EXISTS uq_orders_client_idempotency
    ON orders (client_user_id, idempotency_key)
    WHERE idempotency_key IS NOT NULL;

CREATE INDEX IF NOT EXISTS idx_orders_master_cursor
    ON orders (master_id, created_at DESC, id DESC);

CREATE INDEX IF NOT EXISTS idx_orders_master_status_cursor
    ON orders (master_id, status, created_at DESC, id DESC);

CREATE INDEX IF NOT EXISTS idx_orders_client_cursor
    ON orders (client_user_id, created_at DESC, id DESC);

CREATE TABLE IF NOT EXISTS realtime_events (
    id BIGSERIAL PRIMARY KEY,
    recipient_user_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    event_type TEXT NOT NULL,
    payload JSONB NOT NULL DEFAULT '{}'::jsonb,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX IF NOT EXISTS idx_realtime_events_recipient_id
    ON realtime_events (recipient_user_id, id);

CREATE INDEX IF NOT EXISTS idx_realtime_events_created_at
    ON realtime_events (created_at);
