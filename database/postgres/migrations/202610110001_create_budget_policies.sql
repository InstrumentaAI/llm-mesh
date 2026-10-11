CREATE TABLE budget_policies (
    id UUID PRIMARY KEY,
    client_id UUID NOT NULL REFERENCES clients(id) ON DELETE CASCADE,
    limit_amount BIGINT NOT NULL,
    period_hours INTEGER NOT NULL,
    enabled BOOLEAN NOT NULL DEFAULT TRUE,
    created_at TIMESTAMPTZ NOT NULL DEFAULT CURRENT_TIMESTAMP,
    updated_at TIMESTAMPTZ NOT NULL DEFAULT CURRENT_TIMESTAMP,

    CONSTRAINT budget_policies_client_unique UNIQUE (client_id),
    CONSTRAINT budget_policies_limit_amount_positive CHECK (limit_amount > 0),
    CONSTRAINT budget_policies_period_hours_positive CHECK (period_hours > 0)
);
