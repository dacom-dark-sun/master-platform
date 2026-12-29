-- E07: Каналы уведомлений, токены привязки ботов, анонсы, отписки и очередь jobs (FOR UPDATE SKIP LOCKED)

CREATE TABLE IF NOT EXISTS notification_channels (
    id UUID PRIMARY KEY,
    user_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    channel_type TEXT NOT NULL CHECK (channel_type IN ('email', 'telegram', 'vk', 'max', 'web_push')),
    external_chat_id TEXT,
    push_endpoint TEXT,
    push_p256dh TEXT,
    push_auth TEXT,
    is_enabled BOOLEAN NOT NULL DEFAULT FALSE,
    verified_at TIMESTAMPTZ,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT uq_notification_channels_user_type UNIQUE (user_id, channel_type)
);

CREATE INDEX IF NOT EXISTS idx_notification_channels_user
    ON notification_channels (user_id, is_enabled);

CREATE TABLE IF NOT EXISTS channel_bind_tokens (
    id UUID PRIMARY KEY,
    user_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    channel_type TEXT NOT NULL CHECK (channel_type IN ('telegram', 'vk', 'max')),
    token_hash TEXT NOT NULL UNIQUE,
    expires_at TIMESTAMPTZ NOT NULL,
    used_at TIMESTAMPTZ,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE INDEX IF NOT EXISTS idx_channel_bind_tokens_user
    ON channel_bind_tokens (user_id, channel_type, created_at DESC);

CREATE TABLE IF NOT EXISTS client_unsubscribes (
    id UUID PRIMARY KEY,
    master_id UUID NOT NULL REFERENCES masters(id) ON DELETE CASCADE,
    user_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT uq_client_unsubscribes_master_user UNIQUE (master_id, user_id)
);

CREATE INDEX IF NOT EXISTS idx_client_unsubscribes_user
    ON client_unsubscribes (user_id, master_id);

CREATE TABLE IF NOT EXISTS announcements (
    id UUID PRIMARY KEY,
    master_id UUID NOT NULL REFERENCES masters(id) ON DELETE CASCADE,
    title TEXT NOT NULL,
    body TEXT NOT NULL,
    target_qr_id UUID REFERENCES qr_codes(id) ON DELETE SET NULL,
    target_qr_label TEXT,
    recipients_count INT NOT NULL DEFAULT 0 CHECK (recipients_count >= 0),
    delivered_count INT NOT NULL DEFAULT 0 CHECK (delivered_count >= 0 AND delivered_count <= recipients_count),
    idempotency_key TEXT,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE INDEX IF NOT EXISTS idx_announcements_master_cursor
    ON announcements (master_id, created_at DESC, id DESC);

CREATE UNIQUE INDEX IF NOT EXISTS uq_announcements_master_idempotency
    ON announcements (master_id, idempotency_key)
    WHERE idempotency_key IS NOT NULL;

CREATE TABLE IF NOT EXISTS announcement_deliveries (
    id UUID PRIMARY KEY,
    announcement_id UUID NOT NULL REFERENCES announcements(id) ON DELETE CASCADE,
    master_id UUID NOT NULL REFERENCES masters(id) ON DELETE CASCADE,
    client_id UUID NOT NULL REFERENCES master_clients(id) ON DELETE CASCADE,
    user_id UUID REFERENCES users(id) ON DELETE SET NULL,
    channel_type TEXT NOT NULL CHECK (channel_type IN ('email', 'telegram', 'vk', 'max', 'web_push', 'in_app')),
    status TEXT NOT NULL CHECK (status IN ('queued', 'sent', 'failed', 'skipped_unsubscribed')),
    error_code TEXT,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    delivered_at TIMESTAMPTZ,
    CONSTRAINT uq_announcement_deliveries_unique UNIQUE (announcement_id, client_id, channel_type)
);

CREATE INDEX IF NOT EXISTS idx_announcement_deliveries_announcement
    ON announcement_deliveries (announcement_id, status);

CREATE TABLE IF NOT EXISTS jobs (
    id UUID PRIMARY KEY,
    job_type TEXT NOT NULL CHECK (job_type IN ('deliver_announcement', 'send_notification')),
    status TEXT NOT NULL DEFAULT 'pending' CHECK (status IN ('pending', 'processing', 'done', 'failed')),
    run_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    attempts INT NOT NULL DEFAULT 0 CHECK (attempts >= 0),
    max_attempts INT NOT NULL DEFAULT 5 CHECK (max_attempts > 0 AND max_attempts <= 20),
    dedup_key TEXT NOT NULL UNIQUE,
    payload JSONB NOT NULL DEFAULT '{}'::jsonb,
    last_error_code TEXT,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE INDEX IF NOT EXISTS idx_jobs_pending_run_at
    ON jobs (run_at ASC, created_at ASC)
    WHERE status = 'pending';

CREATE INDEX IF NOT EXISTS idx_jobs_status_updated
    ON jobs (status, updated_at DESC);
