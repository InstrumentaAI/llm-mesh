import { randomUUID } from "node:crypto";

import type { Provider } from "@/provider-types";
import { database } from "@/server/database";

import type { ProviderConfiguration } from "./types";

type ProviderRow = {
  id: string;
  name: string;
  provider_type: Provider["providerType"];
  base_url: string | null;
  credential_reference: string;
  region: string | null;
  enabled: boolean;
  timeout_ms: number | null;
  max_retries: number;
  settings: Record<string, unknown>;
  created_at: Date;
  updated_at: Date;
};

export class ProviderNameConflictError extends Error {}

function provider(row: ProviderRow): Provider {
  return {
    id: row.id,
    name: row.name,
    providerType: row.provider_type,
    baseUrl: row.base_url,
    credentialReference: row.credential_reference,
    region: row.region,
    enabled: row.enabled,
    timeoutMs: row.timeout_ms,
    maxRetries: row.max_retries,
    settings: row.settings,
    createdAt: row.created_at.toISOString(),
    updatedAt: row.updated_at.toISOString(),
  };
}

function isUniqueViolation(error: unknown) {
  return Boolean(error && typeof error === "object" && "code" in error && error.code === "23505");
}

export async function listProviderRecords() {
  const sql = database();
  const rows = await sql<ProviderRow[]>`
    SELECT
      id,
      name,
      provider_type,
      base_url,
      credential_reference,
      region,
      enabled,
      timeout_ms,
      max_retries,
      settings,
      created_at,
      updated_at
    FROM providers
    ORDER BY name
  `;

  return rows.map(provider);
}

export async function findProviderRecord(id: string) {
  const sql = database();
  const rows = await sql<ProviderRow[]>`
    SELECT
      id,
      name,
      provider_type,
      base_url,
      credential_reference,
      region,
      enabled,
      timeout_ms,
      max_retries,
      settings,
      created_at,
      updated_at
    FROM providers
    WHERE id = ${id}
    LIMIT 1
  `;

  return rows[0] ? provider(rows[0]) : null;
}

export async function insertProviderRecord(configuration: ProviderConfiguration) {
  const sql = database();

  try {
    const rows = await sql<ProviderRow[]>`
      INSERT INTO providers (
        id,
        name,
        provider_type,
        base_url,
        credential_reference,
        region,
        enabled,
        timeout_ms,
        max_retries,
        settings
      )
      VALUES (
        ${randomUUID()},
        ${configuration.name},
        ${configuration.providerType},
        ${configuration.baseUrl},
        ${configuration.credentialReference},
        ${configuration.region},
        ${configuration.enabled},
        ${configuration.timeoutMs},
        ${configuration.maxRetries},
        ${JSON.stringify(configuration.settings)}::jsonb
      )
      RETURNING
        id,
        name,
        provider_type,
        base_url,
        credential_reference,
        region,
        enabled,
        timeout_ms,
        max_retries,
        settings,
        created_at,
        updated_at
    `;

    return provider(rows[0]);
  } catch (error) {
    if (isUniqueViolation(error)) {
      throw new ProviderNameConflictError("A provider with this name already exists");
    }
    throw error;
  }
}

export async function updateProviderRecord(id: string, configuration: ProviderConfiguration) {
  const sql = database();

  try {
    const rows = await sql<ProviderRow[]>`
      UPDATE providers
      SET
        name = ${configuration.name},
        base_url = ${configuration.baseUrl},
        credential_reference = ${configuration.credentialReference},
        region = ${configuration.region},
        enabled = ${configuration.enabled},
        timeout_ms = ${configuration.timeoutMs},
        max_retries = ${configuration.maxRetries},
        settings = ${JSON.stringify(configuration.settings)}::jsonb,
        updated_at = CURRENT_TIMESTAMP
      WHERE id = ${id}
      RETURNING
        id,
        name,
        provider_type,
        base_url,
        credential_reference,
        region,
        enabled,
        timeout_ms,
        max_retries,
        settings,
        created_at,
        updated_at
    `;

    return rows[0] ? provider(rows[0]) : null;
  } catch (error) {
    if (isUniqueViolation(error)) {
      throw new ProviderNameConflictError("A provider with this name already exists");
    }
    throw error;
  }
}
