-- Extend the application-level abuse limiter to verification resends.
-- request_type: 1=registration, 2=password reset, 3=verification resend.
ALTER TABLE identity_sensitive_request_attempts
    DROP CONSTRAINT identity_sensitive_request_attempts_request_type_check;
ALTER TABLE identity_sensitive_request_attempts
    ADD CONSTRAINT identity_sensitive_request_attempts_request_type_check
    CHECK (request_type BETWEEN 1 AND 3);

-- Keep a hard ceiling on pending encrypted notification payloads. The runtime
-- enforces global and per-account admission under a transaction advisory lock.
CREATE INDEX identity_notification_deliveries_user_pending_idx
    ON identity_notification_deliveries (user_id, delivery_type, created_at)
    WHERE delivered_at IS NULL;
