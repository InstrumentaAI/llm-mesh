import "server-only";

import type { OverviewSummary } from "@/overview-types";
import { database } from "@/server/database";

type OverviewRow = {
  provider_total: number;
  provider_active: number;
  model_total: number;
  model_available: number;
  client_total: number;
  client_active: number;
  token_quotas: number;
  rate_limits: number;
  model_permissions: number;
  clients_with_token_quota: number;
  clients_with_rate_limit: number;
  clients_with_model_permissions: number;
};

/** Reads the control plane's current configuration totals in one database round trip. */
export async function overviewSummary(): Promise<OverviewSummary> {
  const sql = database();
  const rows = await sql<OverviewRow[]>`
    SELECT
      (SELECT COUNT(*)::INTEGER FROM providers) AS provider_total,
      (SELECT COUNT(*)::INTEGER FROM providers WHERE enabled) AS provider_active,
      (SELECT COUNT(*)::INTEGER FROM models) AS model_total,
      (
        SELECT COUNT(*)::INTEGER
        FROM models
        JOIN providers ON providers.id = models.provider_id
        WHERE models.enabled AND providers.enabled
      ) AS model_available,
      (SELECT COUNT(*)::INTEGER FROM clients) AS client_total,
      (
        SELECT COUNT(*)::INTEGER
        FROM clients
        WHERE status = 'active'
          AND revoked_at IS NULL
          AND (expires_at IS NULL OR expires_at > CURRENT_TIMESTAMP)
      ) AS client_active,
      (SELECT COUNT(*)::INTEGER FROM budget_policies WHERE enabled) AS token_quotas,
      (SELECT COUNT(*)::INTEGER FROM rate_limit_policies WHERE enabled) AS rate_limits,
      (SELECT COUNT(*)::INTEGER FROM client_model_permissions) AS model_permissions,
      (
        SELECT COUNT(DISTINCT client_id)::INTEGER
        FROM budget_policies
        WHERE enabled
      ) AS clients_with_token_quota,
      (
        SELECT COUNT(DISTINCT client_id)::INTEGER
        FROM rate_limit_policies
        WHERE enabled AND client_id IS NOT NULL
      ) AS clients_with_rate_limit,
      (
        SELECT COUNT(DISTINCT client_id)::INTEGER
        FROM client_model_permissions
      ) AS clients_with_model_permissions
  `;
  const row = rows[0];

  return {
    providers: { total: row.provider_total, active: row.provider_active },
    models: { total: row.model_total, available: row.model_available },
    clients: { total: row.client_total, active: row.client_active },
    controls: {
      tokenQuotas: row.token_quotas,
      rateLimits: row.rate_limits,
      modelPermissions: row.model_permissions,
      clientsWithTokenQuota: row.clients_with_token_quota,
      clientsWithRateLimit: row.clients_with_rate_limit,
      clientsWithModelPermissions: row.clients_with_model_permissions,
    },
  };
}
