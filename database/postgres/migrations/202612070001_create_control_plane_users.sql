CREATE TABLE control_plane_users (
    id UUID PRIMARY KEY,
    issuer TEXT NOT NULL,
    subject TEXT NOT NULL,
    email TEXT NOT NULL,
    display_name TEXT,
    role TEXT NOT NULL DEFAULT 'user',
    enabled BOOLEAN NOT NULL DEFAULT TRUE,
    created_at TIMESTAMPTZ NOT NULL DEFAULT CURRENT_TIMESTAMP,
    updated_at TIMESTAMPTZ NOT NULL DEFAULT CURRENT_TIMESTAMP,

    CONSTRAINT control_plane_users_identity_unique UNIQUE (issuer, subject),
    CONSTRAINT control_plane_users_issuer_not_empty CHECK (BTRIM(issuer) <> ''),
    CONSTRAINT control_plane_users_subject_not_empty CHECK (BTRIM(subject) <> ''),
    CONSTRAINT control_plane_users_email_not_empty CHECK (BTRIM(email) <> ''),
    CONSTRAINT control_plane_users_role_supported CHECK (
        role IN ('admin', 'developer', 'user')
    )
);

CREATE INDEX control_plane_users_email_idx ON control_plane_users (LOWER(email));
