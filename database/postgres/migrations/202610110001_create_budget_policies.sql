CREATE TABLE budget_policies (
    id UUID PRIMARY KEY,
    client_id UUID NOT NULL REFERENCES clients(id) ON DELETE CASCADE,
    limit_amount BIGINT NOT NULL,
    period TEXT NOT NULL,
    timezone TEXT NOT NULL,
    enabled BOOLEAN NOT NULL DEFAULT TRUE,
    created_at TIMESTAMPTZ NOT NULL DEFAULT CURRENT_TIMESTAMP,
    updated_at TIMESTAMPTZ NOT NULL DEFAULT CURRENT_TIMESTAMP,

    CONSTRAINT budget_policies_client_unique UNIQUE (client_id),
    CONSTRAINT budget_policies_limit_amount_positive CHECK (limit_amount > 0),
    CONSTRAINT budget_policies_period_not_empty CHECK (BTRIM(period) <> ''),
    CONSTRAINT budget_policies_timezone_not_empty CHECK (BTRIM(timezone) <> '')
);
