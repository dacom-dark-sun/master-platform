-- E08: Долговечная очередь purge_media для 152-ФЗ удаления S3-объектов и снятие конфликта FK с append-only api_audit_log

ALTER TABLE jobs
    DROP CONSTRAINT IF EXISTS jobs_job_type_check;

ALTER TABLE jobs
    ADD CONSTRAINT jobs_job_type_check
    CHECK (job_type IN ('deliver_announcement', 'send_notification', 'purge_media'));

-- Журнал аудита api_audit_log хранит неизменяемые исторические идентификаторы без ON DELETE SET NULL,
-- чтобы триггер trg_api_audit_log_append_only никогда не конфликтовал с каскадными действиями FK.
ALTER TABLE api_audit_log
    DROP CONSTRAINT IF EXISTS api_audit_log_actor_user_id_fkey;

ALTER TABLE api_audit_log
    DROP CONSTRAINT IF EXISTS api_audit_log_api_token_id_fkey;
