CREATE TABLE control_plane_client_memberships (
    user_id UUID NOT NULL REFERENCES control_plane_users(id),
    client_id UUID NOT NULL REFERENCES clients(id) ON DELETE CASCADE,
    role TEXT NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT CURRENT_TIMESTAMP,
    updated_at TIMESTAMPTZ NOT NULL DEFAULT CURRENT_TIMESTAMP,

    PRIMARY KEY (user_id, client_id),
    CONSTRAINT control_plane_client_memberships_role_supported CHECK (
        role IN ('owner', 'developer', 'viewer')
    )
);

CREATE UNIQUE INDEX control_plane_client_memberships_one_owner_idx
ON control_plane_client_memberships (client_id)
WHERE role = 'owner';

CREATE INDEX control_plane_client_memberships_client_id_idx
ON control_plane_client_memberships (client_id);
