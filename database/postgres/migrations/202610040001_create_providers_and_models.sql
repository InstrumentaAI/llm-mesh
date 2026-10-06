CREATE TABLE providers (
    id UUID PRIMARY KEY,
    name TEXT NOT NULL UNIQUE,
    provider_type TEXT NOT NULL,
    base_url TEXT,
    credential_reference TEXT NOT NULL,
    region TEXT,
    enabled BOOLEAN NOT NULL DEFAULT TRUE,
    timeout_ms INTEGER,
    max_retries INTEGER NOT NULL DEFAULT 0,
    settings JSONB NOT NULL DEFAULT '{}'::JSONB,
    created_at TIMESTAMPTZ NOT NULL DEFAULT CURRENT_TIMESTAMP,
    updated_at TIMESTAMPTZ NOT NULL DEFAULT CURRENT_TIMESTAMP,

    CONSTRAINT providers_name_not_empty CHECK (BTRIM(name) <> ''),
    CONSTRAINT providers_type_supported CHECK (
        provider_type IN ('openai')
    ),
    CONSTRAINT providers_credential_reference_not_empty CHECK (
        BTRIM(credential_reference) <> ''
    ),
    CONSTRAINT providers_timeout_positive CHECK (
        timeout_ms IS NULL OR timeout_ms > 0
    ),
    CONSTRAINT providers_max_retries_non_negative CHECK (max_retries >= 0),
    CONSTRAINT providers_settings_is_object CHECK (
        JSONB_TYPEOF(settings) = 'object'
    )
);

CREATE TABLE models (
    id UUID PRIMARY KEY,
    provider_id UUID NOT NULL REFERENCES providers(id),
    name TEXT NOT NULL,
    display_name TEXT,
    model_type TEXT NOT NULL,
    enabled BOOLEAN NOT NULL DEFAULT TRUE,
    supports_streaming BOOLEAN NOT NULL DEFAULT FALSE,
    supports_tools BOOLEAN NOT NULL DEFAULT FALSE,
    supports_vision BOOLEAN NOT NULL DEFAULT FALSE,
    context_window_tokens INTEGER,
    max_output_tokens INTEGER,
    input_token_price NUMERIC,
    cache_read_input_token_price NUMERIC,
    cache_write_input_token_price NUMERIC,
    output_token_price NUMERIC,
    price_per_tokens INTEGER NOT NULL DEFAULT 1000000,
    currency TEXT NOT NULL,
    settings JSONB NOT NULL DEFAULT '{}'::JSONB,
    created_at TIMESTAMPTZ NOT NULL DEFAULT CURRENT_TIMESTAMP,
    updated_at TIMESTAMPTZ NOT NULL DEFAULT CURRENT_TIMESTAMP,

    CONSTRAINT models_provider_name_unique UNIQUE (provider_id, name),
    CONSTRAINT models_name_not_empty CHECK (BTRIM(name) <> ''),
    CONSTRAINT models_type_not_empty CHECK (BTRIM(model_type) <> ''),
    CONSTRAINT models_context_window_positive CHECK (
        context_window_tokens IS NULL OR context_window_tokens > 0
    ),
    CONSTRAINT models_max_output_tokens_positive CHECK (
        max_output_tokens IS NULL OR max_output_tokens > 0
    ),
    CONSTRAINT models_prices_non_negative CHECK (
        (input_token_price IS NULL OR input_token_price >= 0)
        AND (
            cache_read_input_token_price IS NULL
            OR cache_read_input_token_price >= 0
        )
        AND (
            cache_write_input_token_price IS NULL
            OR cache_write_input_token_price >= 0
        )
        AND (output_token_price IS NULL OR output_token_price >= 0)
    ),
    CONSTRAINT models_price_per_tokens_positive CHECK (price_per_tokens > 0),
    CONSTRAINT models_currency_iso_4217 CHECK (
        currency ~ '^[A-Z]{3}$'
    ),
    CONSTRAINT models_settings_is_object CHECK (
        JSONB_TYPEOF(settings) = 'object'
    )
);

CREATE INDEX models_provider_id_idx ON models(provider_id);
