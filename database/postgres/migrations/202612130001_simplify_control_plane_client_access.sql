ALTER TABLE control_plane_users
    DROP CONSTRAINT control_plane_users_role_supported;

UPDATE control_plane_users
SET role = 'viewer', updated_at = CURRENT_TIMESTAMP
WHERE role = 'user';

ALTER TABLE control_plane_users
    ALTER COLUMN role SET DEFAULT 'viewer';

ALTER TABLE control_plane_users
    ADD CONSTRAINT control_plane_users_role_supported CHECK (
        role IN ('admin', 'developer', 'viewer')
    );

CREATE UNIQUE INDEX control_plane_users_single_admin_idx
ON control_plane_users (role)
WHERE role = 'admin';

CREATE TABLE control_plane_client_permissions (
    user_id UUID NOT NULL REFERENCES control_plane_users(id),
    client_id UUID NOT NULL REFERENCES clients(id) ON DELETE CASCADE,
    created_at TIMESTAMPTZ NOT NULL DEFAULT CURRENT_TIMESTAMP,

    PRIMARY KEY (user_id, client_id)
);

INSERT INTO control_plane_client_permissions (user_id, client_id)
SELECT membership.user_id, membership.client_id
FROM control_plane_client_memberships AS membership
JOIN control_plane_users AS users ON users.id = membership.user_id
WHERE users.role = 'developer'
  AND membership.role IN ('owner', 'developer')
ON CONFLICT DO NOTHING;

CREATE INDEX control_plane_client_permissions_client_id_idx
ON control_plane_client_permissions (client_id);

DROP TABLE control_plane_client_memberships;
