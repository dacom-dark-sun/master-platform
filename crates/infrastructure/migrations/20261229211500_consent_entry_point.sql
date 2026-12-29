-- Миграция E02 (дополнение): фиксация точки входа согласия 152-ФЗ (FR4) и усиление аудита.

ALTER TABLE consent_audit_log
    ADD COLUMN IF NOT EXISTS entry_point TEXT NOT NULL DEFAULT 'email_otp_registration';

CREATE INDEX IF NOT EXISTS idx_email_otps_rate_window
    ON email_otps (email, created_at DESC);
