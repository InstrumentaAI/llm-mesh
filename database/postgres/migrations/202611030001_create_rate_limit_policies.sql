CREATE TABLE rate_limit_policies (
    id UUID PRIMARY KEY,
    -- NULL means "any client" or "any model". See docs/rfc/2026-10-29-rate-limiting.md §3.1.
    client_id UUID REFERENCES clients(id) ON DELETE CASCADE,
    model_id UUID REFERENCES models(id) ON DELETE CASCADE,
    limit_value BIGINT NOT NULL,
    window_seconds INTEGER NOT NULL,
    enabled BOOLEAN NOT NULL DEFAULT TRUE,
    created_at TIMESTAMPTZ NOT NULL DEFAULT CURRENT_TIMESTAMP,
    updated_at TIMESTAMPTZ NOT NULL DEFAULT CURRENT_TIMESTAMP,

    CONSTRAINT rate_limit_policies_scope_unique
        UNIQUE NULLS NOT DISTINCT (client_id, model_id, window_seconds),
    CONSTRAINT rate_limit_policies_limit_value_positive CHECK (limit_value > 0),
    CONSTRAINT rate_limit_policies_window_seconds_positive CHECK (window_seconds > 0)
);
