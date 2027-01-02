-- E10: Мультиканальные анонсы, контент-календарь (до 14 дней), временный S3-буфер медиа и кросспостинг в соцсети

CREATE TABLE IF NOT EXISTS social_accounts (
    id UUID PRIMARY KEY,
    master_id UUID NOT NULL REFERENCES masters(id) ON DELETE CASCADE,
    platform TEXT NOT NULL CHECK (platform IN ('telegram_channel', 'telegram_stories', 'vk_group', 'instagram')),
    display_name TEXT NOT NULL,
    external_id TEXT NOT NULL,
    access_token_enc TEXT NOT NULL DEFAULT '',
    refresh_token_enc TEXT,
    secondary_token_enc TEXT,
    token_expires_at TIMESTAMPTZ,
    meta_json JSONB NOT NULL DEFAULT '{}'::jsonb,
    is_active BOOLEAN NOT NULL DEFAULT TRUE,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT uq_social_accounts_master_platform_ext UNIQUE (master_id, platform, external_id)
);

CREATE INDEX IF NOT EXISTS idx_social_accounts_master
    ON social_accounts (master_id, platform, is_active);

CREATE INDEX IF NOT EXISTS idx_social_accounts_expiring
    ON social_accounts (token_expires_at ASC)
    WHERE is_active = TRUE AND token_expires_at IS NOT NULL;

CREATE TABLE IF NOT EXISTS social_media_assets (
    id UUID PRIMARY KEY,
    master_id UUID NOT NULL REFERENCES masters(id) ON DELETE CASCADE,
    s3_key TEXT NOT NULL UNIQUE,
    public_url TEXT NOT NULL,
    mime_type TEXT NOT NULL,
    media_kind TEXT NOT NULL CHECK (media_kind IN ('image', 'video')),
    size_bytes BIGINT NOT NULL CHECK (size_bytes > 0 AND size_bytes <= 52428800),
    width INT CHECK (width IS NULL OR width > 0),
    height INT CHECK (height IS NULL OR height > 0),
    duration_sec INT CHECK (duration_sec IS NULL OR duration_sec >= 0),
    is_uploaded BOOLEAN NOT NULL DEFAULT FALSE,
    expires_at TIMESTAMPTZ NOT NULL,
    deleted_at TIMESTAMPTZ,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE INDEX IF NOT EXISTS idx_social_media_assets_master
    ON social_media_assets (master_id, created_at DESC);

CREATE INDEX IF NOT EXISTS idx_social_media_assets_expiry
    ON social_media_assets (expires_at ASC)
    WHERE deleted_at IS NULL;

CREATE TABLE IF NOT EXISTS social_posts (
    id UUID PRIMARY KEY,
    master_id UUID NOT NULL REFERENCES masters(id) ON DELETE CASCADE,
    title TEXT NOT NULL,
    body TEXT NOT NULL,
    status TEXT NOT NULL CHECK (status IN (
        'draft', 'scheduled', 'publishing', 'published', 'partial_failed', 'failed', 'cancelled'
    )),
    scheduled_at TIMESTAMPTZ,
    publish_to_clients BOOLEAN NOT NULL DEFAULT FALSE,
    client_target_qr_id UUID REFERENCES qr_codes(id) ON DELETE SET NULL,
    client_announcement_id UUID REFERENCES announcements(id) ON DELETE SET NULL,
    media_ids JSONB NOT NULL DEFAULT '[]'::jsonb,
    created_by_agent BOOLEAN NOT NULL DEFAULT FALSE,
    idempotency_key TEXT,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    published_at TIMESTAMPTZ
);

CREATE INDEX IF NOT EXISTS idx_social_posts_master_cursor
    ON social_posts (master_id, COALESCE(scheduled_at, created_at) DESC, id DESC);

CREATE INDEX IF NOT EXISTS idx_social_posts_master_calendar
    ON social_posts (master_id, scheduled_at ASC)
    WHERE status IN ('scheduled', 'publishing');

CREATE UNIQUE INDEX IF NOT EXISTS uq_social_posts_master_idempotency
    ON social_posts (master_id, idempotency_key)
    WHERE idempotency_key IS NOT NULL;

CREATE TABLE IF NOT EXISTS social_post_targets (
    id UUID PRIMARY KEY,
    post_id UUID NOT NULL REFERENCES social_posts(id) ON DELETE CASCADE,
    master_id UUID NOT NULL REFERENCES masters(id) ON DELETE CASCADE,
    social_account_id UUID NOT NULL REFERENCES social_accounts(id) ON DELETE CASCADE,
    platform TEXT NOT NULL CHECK (platform IN ('telegram_channel', 'telegram_stories', 'vk_group', 'instagram')),
    post_kind TEXT NOT NULL CHECK (post_kind IN ('post', 'story', 'reel')),
    caption_override TEXT,
    story_link_url TEXT,
    status TEXT NOT NULL CHECK (status IN (
        'draft', 'scheduled', 'publishing', 'awaiting_container', 'published', 'failed', 'cancelled'
    )),
    external_container_id TEXT,
    external_post_id TEXT,
    external_url TEXT,
    error_message TEXT,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    published_at TIMESTAMPTZ,
    CONSTRAINT uq_social_post_targets_unique UNIQUE (post_id, social_account_id, post_kind)
);

CREATE INDEX IF NOT EXISTS idx_social_post_targets_post
    ON social_post_targets (post_id, status);

ALTER TABLE jobs
    DROP CONSTRAINT IF EXISTS jobs_job_type_check;

ALTER TABLE jobs
    ADD CONSTRAINT jobs_job_type_check
    CHECK (job_type IN (
        'deliver_announcement',
        'send_notification',
        'purge_media',
        'publish_social_post',
        'poll_ig_container',
        'refresh_social_token',
        'purge_social_media'
    ));
