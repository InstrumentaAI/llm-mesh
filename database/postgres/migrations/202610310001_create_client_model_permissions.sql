CREATE TABLE client_model_permissions (
    client_id UUID NOT NULL REFERENCES clients(id) ON DELETE CASCADE,
    model_id UUID NOT NULL REFERENCES models(id) ON DELETE CASCADE,
    effect TEXT NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT CURRENT_TIMESTAMP,
    updated_at TIMESTAMPTZ NOT NULL DEFAULT CURRENT_TIMESTAMP,

    PRIMARY KEY (client_id, model_id),
    CONSTRAINT client_model_permissions_effect_supported CHECK (
        effect IN ('allow', 'deny')
    )
);

CREATE INDEX client_model_permissions_model_id_idx ON client_model_permissions(model_id);
