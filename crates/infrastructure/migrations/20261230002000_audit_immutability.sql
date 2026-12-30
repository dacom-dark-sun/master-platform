-- E08: Неизменяемость журнала аудита api_audit_log на уровне PostgreSQL (append-only)

CREATE OR REPLACE FUNCTION prevent_api_audit_log_mutation()
RETURNS TRIGGER AS $$
BEGIN
    RAISE EXCEPTION 'api_audit_log is append-only and cannot be modified or deleted';
END;
$$ LANGUAGE plpgsql;

DROP TRIGGER IF EXISTS trg_api_audit_log_append_only ON api_audit_log;
CREATE TRIGGER trg_api_audit_log_append_only
    BEFORE UPDATE OR DELETE ON api_audit_log
    FOR EACH ROW
    EXECUTE FUNCTION prevent_api_audit_log_mutation();
