CREATE TABLE clients (
    id UUID PRIMARY KEY,
    name TEXT NOT NULL UNIQUE,
    display_name TEXT,
    client_type TEXT NOT NULL,
    status TEXT NOT NULL,
    client_api_key_hash BYTEA NOT NULL UNIQUE,
    expires_at TIMESTAMPTZ,
    revoked_at TIMESTAMPTZ,
    last_used_at TIMESTAMPTZ,
    metadata JSONB NOT NULL DEFAULT '{}'::JSONB,
    created_at TIMESTAMPTZ NOT NULL DEFAULT CURRENT_TIMESTAMP,
    updated_at TIMESTAMPTZ NOT NULL DEFAULT CURRENT_TIMESTAMP,

    CONSTRAINT clients_name_not_empty CHECK (BTRIM(name) <> ''),
    CONSTRAINT clients_type_supported CHECK (
        client_type IN ('service', 'user', 'automation')
    ),
    CONSTRAINT clients_status_supported CHECK (
        status IN ('active', 'disabled')
    ),
    CONSTRAINT clients_api_key_hash_sha256 CHECK (
        OCTET_LENGTH(client_api_key_hash) = 32
    ),
    CONSTRAINT clients_metadata_is_object CHECK (
        JSONB_TYPEOF(metadata) = 'object'
    )
);
