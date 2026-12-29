-- E06: Изолированная CRM мастера (master_clients) и транзакционный бонусный журнал (bonus_ledger)

CREATE TABLE IF NOT EXISTS master_clients (
    id UUID PRIMARY KEY,
    master_id UUID NOT NULL REFERENCES masters(id) ON DELETE CASCADE,
    user_id UUID REFERENCES users(id) ON DELETE SET NULL,
    display_name TEXT NOT NULL,
    email TEXT,
    phone TEXT,
    source_qr_id UUID REFERENCES qr_codes(id) ON DELETE SET NULL,
    source_label TEXT NOT NULL DEFAULT '',
    notes TEXT NOT NULL DEFAULT '',
    bonus_balance INT NOT NULL DEFAULT 0 CHECK (bonus_balance >= 0),
    orders_count INT NOT NULL DEFAULT 0 CHECK (orders_count >= 0),
    total_spent_kopeks BIGINT NOT NULL DEFAULT 0 CHECK (total_spent_kopeks >= 0),
    last_order_at TIMESTAMPTZ,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE UNIQUE INDEX IF NOT EXISTS uq_master_clients_master_user
    ON master_clients (master_id, user_id)
    WHERE user_id IS NOT NULL;

CREATE UNIQUE INDEX IF NOT EXISTS uq_master_clients_master_email
    ON master_clients (master_id, lower(email))
    WHERE email IS NOT NULL AND email <> '';

CREATE INDEX IF NOT EXISTS idx_master_clients_cursor
    ON master_clients (master_id, created_at DESC, id DESC);

CREATE INDEX IF NOT EXISTS idx_master_clients_user
    ON master_clients (user_id, last_order_at DESC NULLS LAST, created_at DESC)
    WHERE user_id IS NOT NULL;

CREATE TABLE IF NOT EXISTS bonus_ledger (
    id UUID PRIMARY KEY,
    master_id UUID NOT NULL REFERENCES masters(id) ON DELETE CASCADE,
    client_id UUID NOT NULL REFERENCES master_clients(id) ON DELETE CASCADE,
    order_id UUID REFERENCES orders(id) ON DELETE SET NULL,
    delta_points INT NOT NULL CHECK (delta_points <> 0),
    balance_after INT NOT NULL CHECK (balance_after >= 0),
    reason TEXT NOT NULL,
    idempotency_key TEXT NOT NULL UNIQUE,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX IF NOT EXISTS idx_bonus_ledger_client_cursor
    ON bonus_ledger (master_id, client_id, created_at DESC, id DESC);
