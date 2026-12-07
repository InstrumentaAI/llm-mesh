import "server-only";

import { createHash, randomBytes, randomUUID } from "node:crypto";

import type {
  ClientMembership,
  ClientMembershipRole,
  ClientModelPermission,
  ClientType,
  GatewayClient,
} from "@/client-types";
import { database } from "@/server/database";

import type { ClientCreate, ModelPermissionUpdate } from "./types";

type ClientRow = {
  id: string;
  name: string;
  display_name: string | null;
  client_type: ClientType;
  status: "active" | "disabled";
  expires_at: Date | null;
  revoked_at: Date | null;
  created_at: Date;
  updated_at: Date;
  membership_role: ClientMembershipRole | null;
};

type MembershipRow = {
  user_id: string;
  email: string;
  display_name: string | null;
  role: ClientMembershipRole;
};

type ModelPermissionRow = {
  model_id: string;
  catalog_name: string;
  effect: "allow" | "deny";
};

export class ClientNameConflictError extends Error {}
export class ClientMembershipConflictError extends Error {}

function gatewayClient(row: ClientRow): GatewayClient {
  return {
    id: row.id,
    name: row.name,
    displayName: row.display_name,
    clientType: row.client_type,
    status: row.status,
    expiresAt: row.expires_at?.toISOString() ?? null,
    revokedAt: row.revoked_at?.toISOString() ?? null,
    createdAt: row.created_at.toISOString(),
    updatedAt: row.updated_at.toISOString(),
    membershipRole: row.membership_role,
  };
}

function uniqueViolation(error: unknown): boolean {
  return Boolean(error && typeof error === "object" && "code" in error && error.code === "23505");
}

const CLIENT_COLUMNS = `
  c.id,
  c.name,
  c.display_name,
  c.client_type,
  c.status,
  c.expires_at,
  c.revoked_at,
  c.created_at,
  c.updated_at
`;

export async function listClientRecords(userId: string, globalAdmin: boolean) {
  const sql = database();
  const rows = globalAdmin
    ? await sql<ClientRow[]>`
        SELECT ${sql.unsafe(CLIENT_COLUMNS)}, membership.role AS membership_role
        FROM clients AS c
        LEFT JOIN control_plane_client_memberships AS membership
          ON membership.client_id = c.id AND membership.user_id = ${userId}
        ORDER BY c.name
      `
    : await sql<ClientRow[]>`
        SELECT ${sql.unsafe(CLIENT_COLUMNS)}, membership.role AS membership_role
        FROM clients AS c
        JOIN control_plane_client_memberships AS membership
          ON membership.client_id = c.id AND membership.user_id = ${userId}
        ORDER BY c.name
      `;

  return rows.map(gatewayClient);
}

export async function findClientRecord(clientId: string, userId: string) {
  const sql = database();
  const rows = await sql<ClientRow[]>`
    SELECT ${sql.unsafe(CLIENT_COLUMNS)}, membership.role AS membership_role
    FROM clients AS c
    LEFT JOIN control_plane_client_memberships AS membership
      ON membership.client_id = c.id AND membership.user_id = ${userId}
    WHERE c.id = ${clientId}
    LIMIT 1
  `;

  return rows[0] ? gatewayClient(rows[0]) : null;
}

export async function insertClientRecord(configuration: ClientCreate, ownerUserId: string) {
  const sql = database();
  const apiKey = `llm_mesh_${randomBytes(32).toString("base64url")}`;
  const apiKeyHash = createHash("sha256").update(apiKey).digest();

  try {
    const client = await sql.begin(async (transaction) => {
      const rows = await transaction<ClientRow[]>`
        INSERT INTO clients (
          id,
          name,
          display_name,
          client_type,
          status,
          client_api_key_hash,
          expires_at
        )
        VALUES (
          ${randomUUID()},
          ${configuration.name},
          ${configuration.displayName},
          ${configuration.clientType},
          'active',
          ${apiKeyHash},
          ${configuration.expiresAt}
        )
        RETURNING
          id,
          name,
          display_name,
          client_type,
          status,
          expires_at,
          revoked_at,
          created_at,
          updated_at,
          'owner'::TEXT AS membership_role
      `;

      await transaction`
        INSERT INTO control_plane_client_memberships (user_id, client_id, role)
        VALUES (${ownerUserId}, ${rows[0].id}, 'owner')
      `;

      return gatewayClient(rows[0]);
    });

    return { client, apiKey };
  } catch (error) {
    if (uniqueViolation(error)) {
      throw new ClientNameConflictError("A client with this name already exists");
    }
    throw error;
  }
}

export async function listClientMembershipRecords(clientId: string) {
  const sql = database();
  const rows = await sql<MembershipRow[]>`
    SELECT users.id AS user_id, users.email, users.display_name, membership.role
    FROM control_plane_client_memberships AS membership
    JOIN control_plane_users AS users ON users.id = membership.user_id
    WHERE membership.client_id = ${clientId}
    ORDER BY membership.role, users.email
  `;

  return rows.map<ClientMembership>((row) => ({
    userId: row.user_id,
    email: row.email,
    name: row.display_name,
    role: row.role,
  }));
}

export async function listClientModelPermissionRecords(clientId: string) {
  const sql = database();
  const rows = await sql<ModelPermissionRow[]>`
    SELECT permission.model_id, models.catalog_name, permission.effect
    FROM client_model_permissions AS permission
    JOIN models ON models.id = permission.model_id
    WHERE permission.client_id = ${clientId}
    ORDER BY models.catalog_name
  `;

  return rows.map<ClientModelPermission>((row) => ({
    modelId: row.model_id,
    catalogName: row.catalog_name,
    effect: row.effect,
  }));
}

export async function replaceClientModelPermissionRecords(
  clientId: string,
  permissions: ModelPermissionUpdate[],
) {
  const sql = database();

  await sql.begin(async (transaction) => {
    await transaction`DELETE FROM client_model_permissions WHERE client_id = ${clientId}`;

    for (const permission of permissions) {
      await transaction`
        INSERT INTO client_model_permissions (client_id, model_id, effect)
        VALUES (${clientId}, ${permission.modelId}, ${permission.effect})
      `;
    }
  });
}

export async function upsertClientMembershipRecord(
  clientId: string,
  issuer: string,
  email: string,
  role: Exclude<ClientMembershipRole, "owner">,
) {
  const sql = database();
  const users = await sql<{ id: string }[]>`
    SELECT id FROM control_plane_users
    WHERE issuer = ${issuer} AND LOWER(email) = ${email.toLowerCase()} AND enabled
    LIMIT 1
  `;

  if (!users[0]) {
    return null;
  }

  try {
    const rows = await sql<MembershipRow[]>`
      INSERT INTO control_plane_client_memberships (user_id, client_id, role)
      VALUES (${users[0].id}, ${clientId}, ${role})
      ON CONFLICT (user_id, client_id) DO UPDATE
      SET role = EXCLUDED.role, updated_at = CURRENT_TIMESTAMP
      WHERE control_plane_client_memberships.role <> 'owner'
      RETURNING
        user_id,
        ${email.toLowerCase()}::TEXT AS email,
        NULL::TEXT AS display_name,
        role
    `;

    if (!rows[0]) {
      throw new ClientMembershipConflictError("Client ownership must be transferred explicitly");
    }

    return rows[0];
  } catch (error) {
    if (uniqueViolation(error)) {
      throw new ClientMembershipConflictError("Client membership could not be updated");
    }
    throw error;
  }
}

export async function deleteClientMembershipRecord(clientId: string, userId: string) {
  const sql = database();
  const rows = await sql<{ role: ClientMembershipRole }[]>`
    DELETE FROM control_plane_client_memberships
    WHERE client_id = ${clientId} AND user_id = ${userId} AND role <> 'owner'
    RETURNING role
  `;
  return Boolean(rows[0]);
}

export async function transferClientOwnershipRecord(
  clientId: string,
  currentOwnerId: string,
  nextOwnerId: string,
) {
  const sql = database();

  return sql.begin(async (transaction) => {
    const target = await transaction<{ role: ClientMembershipRole }[]>`
      SELECT role
      FROM control_plane_client_memberships
      WHERE client_id = ${clientId} AND user_id = ${nextOwnerId}
      FOR UPDATE
    `;

    if (!target[0]) {
      return false;
    }

    await transaction`
      UPDATE control_plane_client_memberships
      SET role = 'developer', updated_at = CURRENT_TIMESTAMP
      WHERE client_id = ${clientId} AND user_id = ${currentOwnerId} AND role = 'owner'
    `;
    await transaction`
      UPDATE control_plane_client_memberships
      SET role = 'owner', updated_at = CURRENT_TIMESTAMP
      WHERE client_id = ${clientId} AND user_id = ${nextOwnerId}
    `;
    return true;
  });
}

export async function assignInitialClientOwnerRecord(clientId: string, ownerUserId: string) {
  const sql = database();
  const rows = await sql<{ user_id: string }[]>`
    UPDATE control_plane_client_memberships
    SET role = 'owner', updated_at = CURRENT_TIMESTAMP
    WHERE client_id = ${clientId} AND user_id = ${ownerUserId}
    RETURNING user_id
  `;
  return Boolean(rows[0]);
}

export async function revokeClientRecord(clientId: string) {
  const sql = database();
  const rows = await sql<{ id: string }[]>`
    UPDATE clients
    SET revoked_at = COALESCE(revoked_at, CURRENT_TIMESTAMP), updated_at = CURRENT_TIMESTAMP
    WHERE id = ${clientId}
    RETURNING id
  `;
  return Boolean(rows[0]);
}
