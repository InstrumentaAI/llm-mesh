import "server-only";

import { createHash, randomBytes, randomUUID } from "node:crypto";

import type {
  ClientBudgetPolicy,
  ClientDeveloper,
  ClientModelPermission,
  ClientRateLimitPolicy,
  ClientType,
  GatewayClient,
} from "@/client-types";
import { database } from "@/server/database";

import type {
  BudgetPolicyUpdate,
  ClientCreate,
  ModelPermissionUpdate,
  RateLimitPolicyUpdate,
} from "./types";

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
  can_modify: boolean;
};

type DeveloperRow = { user_id: string; email: string; display_name: string | null };
type ModelPermissionRow = { model_id: string; catalog_name: string; effect: "allow" | "deny" };
type BudgetPolicyRow = { quota: string; period_hours: number; enabled: boolean };
type RateLimitPolicyRow = {
  id: string;
  limit_value: string;
  window_seconds: number;
  enabled: boolean;
};

export class ClientNameConflictError extends Error {}
export class ClientDeveloperConflictError extends Error {}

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
    canModify: row.can_modify,
  };
}

function uniqueViolation(error: unknown): boolean {
  return Boolean(error && typeof error === "object" && "code" in error && error.code === "23505");
}

const CLIENT_COLUMNS = `
  c.id, c.name, c.display_name, c.client_type, c.status, c.expires_at,
  c.revoked_at, c.created_at, c.updated_at
`;

export async function listClientRecords(
  userId: string,
  globalAdmin: boolean,
  developer: boolean,
) {
  const sql = database();
  const rows = await sql<ClientRow[]>`
    SELECT
      ${sql.unsafe(CLIENT_COLUMNS)},
      ${globalAdmin} OR (${developer} AND permission.user_id IS NOT NULL) AS can_modify
    FROM clients AS c
    LEFT JOIN control_plane_client_permissions AS permission
      ON permission.client_id = c.id AND permission.user_id = ${userId}
    ORDER BY c.name
  `;
  return rows.map(gatewayClient);
}

export async function findClientRecord(
  clientId: string,
  userId: string,
  globalAdmin: boolean,
  developer: boolean,
) {
  const sql = database();
  const rows = await sql<ClientRow[]>`
    SELECT
      ${sql.unsafe(CLIENT_COLUMNS)},
      ${globalAdmin} OR (${developer} AND permission.user_id IS NOT NULL) AS can_modify
    FROM clients AS c
    LEFT JOIN control_plane_client_permissions AS permission
      ON permission.client_id = c.id AND permission.user_id = ${userId}
    WHERE c.id = ${clientId}
    LIMIT 1
  `;
  return rows[0] ? gatewayClient(rows[0]) : null;
}

export async function insertClientRecord(configuration: ClientCreate) {
  const sql = database();
  const apiKey = `llm_mesh_${randomBytes(32).toString("base64url")}`;
  const apiKeyHash = createHash("sha256").update(apiKey).digest();

  try {
    const rows = await sql<ClientRow[]>`
      INSERT INTO clients (
        id, name, display_name, client_type, status, client_api_key_hash, expires_at
      )
      VALUES (
        ${randomUUID()}, ${configuration.name}, ${configuration.displayName},
        ${configuration.clientType}, 'active', ${apiKeyHash}, ${configuration.expiresAt}
      )
      RETURNING
        id, name, display_name, client_type, status, expires_at, revoked_at,
        created_at, updated_at, TRUE AS can_modify
    `;
    return { client: gatewayClient(rows[0]), apiKey };
  } catch (error) {
    if (uniqueViolation(error)) {
      throw new ClientNameConflictError("A client with this name already exists");
    }
    throw error;
  }
}

export async function listClientDeveloperRecords(clientId: string) {
  const sql = database();
  const rows = await sql<DeveloperRow[]>`
    SELECT users.id AS user_id, users.email, users.display_name
    FROM control_plane_client_permissions AS permission
    JOIN control_plane_users AS users ON users.id = permission.user_id
    WHERE permission.client_id = ${clientId}
    ORDER BY users.email
  `;
  return rows.map<ClientDeveloper>((row) => ({
    userId: row.user_id,
    email: row.email,
    name: row.display_name,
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

export async function findClientBudgetPolicyRecord(clientId: string) {
  const sql = database();
  const rows = await sql<BudgetPolicyRow[]>`
    SELECT limit_amount::TEXT AS quota, period_hours, enabled
    FROM budget_policies
    WHERE client_id = ${clientId}
    LIMIT 1
  `;

  return rows[0]
    ? {
        quota: rows[0].quota,
        periodHours: rows[0].period_hours,
        enabled: rows[0].enabled,
      } satisfies ClientBudgetPolicy
    : null;
}

export async function listClientRateLimitPolicyRecords(clientId: string) {
  const sql = database();
  const rows = await sql<RateLimitPolicyRow[]>`
    SELECT id, limit_value::TEXT AS limit_value, window_seconds, enabled
    FROM rate_limit_policies
    WHERE client_id = ${clientId} AND model_id IS NULL
    ORDER BY window_seconds
  `;

  return rows.map<ClientRateLimitPolicy>((row) => ({
    id: row.id,
    limitValue: row.limit_value,
    windowSeconds: row.window_seconds,
    enabled: row.enabled,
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

export async function replaceClientBudgetPolicyRecord(
  clientId: string,
  policy: BudgetPolicyUpdate,
) {
  const sql = database();
  if (!policy) {
    await sql`DELETE FROM budget_policies WHERE client_id = ${clientId}`;
    return;
  }

  await sql`
    INSERT INTO budget_policies (id, client_id, limit_amount, period_hours, enabled)
    VALUES (${randomUUID()}, ${clientId}, ${policy.quota}, ${policy.periodHours}, ${policy.enabled})
    ON CONFLICT (client_id) DO UPDATE
    SET
      limit_amount = EXCLUDED.limit_amount,
      period_hours = EXCLUDED.period_hours,
      enabled = EXCLUDED.enabled,
      updated_at = CURRENT_TIMESTAMP
  `;
}

export async function replaceClientRateLimitPolicyRecords(
  clientId: string,
  policies: RateLimitPolicyUpdate[],
) {
  const sql = database();
  await sql.begin(async (transaction) => {
    const existing = await transaction<{ id: string; window_seconds: number }[]>`
      SELECT id, window_seconds
      FROM rate_limit_policies
      WHERE client_id = ${clientId} AND model_id IS NULL
      FOR UPDATE
    `;
    const policyIds = new Map(existing.map((policy) => [policy.window_seconds, policy.id]));

    await transaction`
      DELETE FROM rate_limit_policies
      WHERE client_id = ${clientId} AND model_id IS NULL
    `;

    for (const policy of policies) {
      await transaction`
        INSERT INTO rate_limit_policies (
          id, client_id, model_id, limit_value, window_seconds, enabled
        )
        VALUES (
          ${policyIds.get(policy.windowSeconds) ?? randomUUID()},
          ${clientId}, NULL, ${policy.limitValue},
          ${policy.windowSeconds}, ${policy.enabled}
        )
      `;
    }
  });
}

export async function assignClientDeveloperRecord(clientId: string, issuer: string, email: string) {
  const sql = database();
  const users = await sql<{ id: string }[]>`
    SELECT id
    FROM control_plane_users
    WHERE issuer = ${issuer}
      AND LOWER(email) = ${email.toLowerCase()}
      AND role = 'developer'
      AND enabled
    LIMIT 1
  `;
  if (!users[0]) return null;

  try {
    await sql`
      INSERT INTO control_plane_client_permissions (user_id, client_id)
      VALUES (${users[0].id}, ${clientId})
      ON CONFLICT (user_id, client_id) DO NOTHING
    `;
    return true;
  } catch (error) {
    if (uniqueViolation(error)) {
      throw new ClientDeveloperConflictError("Developer access could not be assigned");
    }
    throw error;
  }
}

export async function deleteClientDeveloperRecord(clientId: string, userId: string) {
  const sql = database();
  const rows = await sql<{ user_id: string }[]>`
    DELETE FROM control_plane_client_permissions
    WHERE client_id = ${clientId} AND user_id = ${userId}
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
