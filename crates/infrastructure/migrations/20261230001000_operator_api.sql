-- E08: Панель оператора, жалобы, модерация рассылок, аудит API и 152-ФЗ обезличивание

ALTER TABLE masters
    ADD COLUMN IF NOT EXISTS is_broadcasts_blocked BOOLEAN NOT NULL DEFAULT FALSE;

CREATE TABLE IF NOT EXISTS abuse_reports (
    id UUID PRIMARY KEY,
    reporter_user_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    target_master_id UUID NOT NULL REFERENCES masters(id) ON DELETE CASCADE,
    announcement_id UUID REFERENCES announcements(id) ON DELETE SET NULL,
    reason TEXT NOT NULL CHECK (reason IN ('spam', 'fraud', 'inappropriate', 'pdn_violation', 'other')),
    details TEXT NOT NULL DEFAULT '',
    status TEXT NOT NULL DEFAULT 'open' CHECK (status IN ('open', 'resolved', 'dismissed')),
    resolution_note TEXT NOT NULL DEFAULT '',
    resolved_by_user_id UUID REFERENCES users(id) ON DELETE SET NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    resolved_at TIMESTAMPTZ
);

CREATE INDEX IF NOT EXISTS idx_abuse_reports_cursor
    ON abuse_reports (created_at DESC, id DESC);

CREATE INDEX IF NOT EXISTS idx_abuse_reports_status_cursor
    ON abuse_reports (status, created_at DESC, id DESC);

CREATE TABLE IF NOT EXISTS api_audit_log (
    id UUID PRIMARY KEY,
    actor_user_id UUID REFERENCES users(id) ON DELETE SET NULL,
    api_token_id UUID REFERENCES api_tokens(id) ON DELETE SET NULL,
    action TEXT NOT NULL,
    target_type TEXT NOT NULL,
    target_id UUID,
    outcome TEXT NOT NULL CHECK (outcome IN ('success', 'denied', 'error')),
    meta JSONB NOT NULL DEFAULT '{}'::jsonb,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE INDEX IF NOT EXISTS idx_api_audit_log_cursor
    ON api_audit_log (created_at DESC, id DESC);

CREATE INDEX IF NOT EXISTS idx_api_audit_log_actor
    ON api_audit_log (actor_user_id, created_at DESC);
