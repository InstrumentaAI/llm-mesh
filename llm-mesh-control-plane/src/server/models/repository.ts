import { randomUUID } from "node:crypto";

import type { Model } from "@/model-types";
import { database } from "@/server/database";

import type { ModelConfiguration, ModelUpdate } from "./types";

type ModelRow = {
  id: string;
  provider_id: string;
  provider_name: string;
  catalog_name: string;
  name: string;
  display_name: string | null;
  model_type: Model["modelType"];
  enabled: boolean;
  supports_streaming: boolean;
  supports_tools: boolean;
  supports_vision: boolean;
  context_window_tokens: number | null;
  max_output_tokens: number | null;
  input_token_price: string | null;
  cache_read_input_token_price: string | null;
  cache_write_input_token_price: string | null;
  output_token_price: string | null;
  price_per_tokens: number;
  currency: string;
  created_at: Date;
  updated_at: Date;
};

export class ModelConflictError extends Error {}
export class ModelProviderNotFoundError extends Error {}

function model(row: ModelRow): Model {
  return {
    id: row.id,
    providerId: row.provider_id,
    providerName: row.provider_name,
    catalogName: row.catalog_name,
    name: row.name,
    displayName: row.display_name,
    modelType: row.model_type,
    enabled: row.enabled,
    supportsStreaming: row.supports_streaming,
    supportsTools: row.supports_tools,
    supportsVision: row.supports_vision,
    contextWindowTokens: row.context_window_tokens,
    maxOutputTokens: row.max_output_tokens,
    inputTokenPrice: row.input_token_price,
    cacheReadInputTokenPrice: row.cache_read_input_token_price,
    cacheWriteInputTokenPrice: row.cache_write_input_token_price,
    outputTokenPrice: row.output_token_price,
    pricePerTokens: row.price_per_tokens,
    currency: row.currency,
    createdAt: row.created_at.toISOString(),
    updatedAt: row.updated_at.toISOString(),
  };
}

function isUniqueViolation(error: unknown) {
  return Boolean(error && typeof error === "object" && "code" in error && error.code === "23505");
}

export async function listModelRecords() {
  const sql = database();
  const rows = await sql<ModelRow[]>`
    SELECT
      models.id,
      models.provider_id,
      providers.name AS provider_name,
      models.catalog_name,
      models.name,
      models.display_name,
      models.model_type,
      models.enabled,
      models.supports_streaming,
      models.supports_tools,
      models.supports_vision,
      models.context_window_tokens,
      models.max_output_tokens,
      models.input_token_price,
      models.cache_read_input_token_price,
      models.cache_write_input_token_price,
      models.output_token_price,
      models.price_per_tokens,
      models.currency,
      models.created_at,
      models.updated_at
    FROM models
    JOIN providers ON providers.id = models.provider_id
    ORDER BY models.catalog_name
  `;

  return rows.map(model);
}

export async function findModelRecord(id: string) {
  const sql = database();
  const rows = await sql<ModelRow[]>`
    SELECT
      models.id,
      models.provider_id,
      providers.name AS provider_name,
      models.catalog_name,
      models.name,
      models.display_name,
      models.model_type,
      models.enabled,
      models.supports_streaming,
      models.supports_tools,
      models.supports_vision,
      models.context_window_tokens,
      models.max_output_tokens,
      models.input_token_price,
      models.cache_read_input_token_price,
      models.cache_write_input_token_price,
      models.output_token_price,
      models.price_per_tokens,
      models.currency,
      models.created_at,
      models.updated_at
    FROM models
    JOIN providers ON providers.id = models.provider_id
    WHERE models.id = ${id}
    LIMIT 1
  `;

  return rows[0] ? model(rows[0]) : null;
}

export async function insertModelRecord(configuration: ModelConfiguration) {
  const sql = database();

  try {
    const rows = await sql<ModelRow[]>`
      WITH inserted AS (
        INSERT INTO models (
          id,
          provider_id,
          catalog_name,
          name,
          display_name,
          model_type,
          enabled,
          supports_streaming,
          supports_tools,
          supports_vision,
          context_window_tokens,
          max_output_tokens,
          input_token_price,
          cache_read_input_token_price,
          cache_write_input_token_price,
          output_token_price,
          price_per_tokens,
          currency,
          settings
        )
        SELECT
          ${randomUUID()},
          providers.id,
          providers.name || '/' || ${configuration.name},
          ${configuration.name},
          ${configuration.displayName},
          ${configuration.modelType},
          ${configuration.enabled},
          ${configuration.supportsStreaming},
          ${configuration.supportsTools},
          ${configuration.supportsVision},
          ${configuration.contextWindowTokens},
          ${configuration.maxOutputTokens},
          ${configuration.inputTokenPrice},
          ${configuration.cacheReadInputTokenPrice},
          ${configuration.cacheWriteInputTokenPrice},
          ${configuration.outputTokenPrice},
          ${configuration.pricePerTokens},
          ${configuration.currency},
          ${sql.json({})}
        FROM providers
        WHERE providers.id = ${configuration.providerId}
        RETURNING *
      )
      SELECT
        inserted.id,
        inserted.provider_id,
        providers.name AS provider_name,
        inserted.catalog_name,
        inserted.name,
        inserted.display_name,
        inserted.model_type,
        inserted.enabled,
        inserted.supports_streaming,
        inserted.supports_tools,
        inserted.supports_vision,
        inserted.context_window_tokens,
        inserted.max_output_tokens,
        inserted.input_token_price,
        inserted.cache_read_input_token_price,
        inserted.cache_write_input_token_price,
        inserted.output_token_price,
        inserted.price_per_tokens,
        inserted.currency,
        inserted.created_at,
        inserted.updated_at
      FROM inserted
      JOIN providers ON providers.id = inserted.provider_id
    `;

    if (!rows[0]) {
      throw new ModelProviderNotFoundError("Provider was not found");
    }
    return model(rows[0]);
  } catch (error) {
    if (isUniqueViolation(error)) {
      throw new ModelConflictError("A model with this catalog name already exists");
    }
    throw error;
  }
}

export async function updateModelRecord(id: string, update: ModelUpdate) {
  const sql = database();

  const rows = await sql<ModelRow[]>`
    WITH updated AS (
      UPDATE models
      SET
        display_name = CASE
          WHEN ${update.displayName !== undefined} THEN ${update.displayName ?? null}
          ELSE display_name
        END,
        model_type = CASE
          WHEN ${update.modelType !== undefined} THEN ${update.modelType ?? null}
          ELSE model_type
        END,
        enabled = CASE
          WHEN ${update.enabled !== undefined} THEN ${update.enabled ?? null}
          ELSE enabled
        END,
        supports_streaming = CASE
          WHEN ${update.supportsStreaming !== undefined} THEN ${update.supportsStreaming ?? null}
          ELSE supports_streaming
        END,
        supports_tools = CASE
          WHEN ${update.supportsTools !== undefined} THEN ${update.supportsTools ?? null}
          ELSE supports_tools
        END,
        supports_vision = CASE
          WHEN ${update.supportsVision !== undefined} THEN ${update.supportsVision ?? null}
          ELSE supports_vision
        END,
        context_window_tokens = CASE
          WHEN ${update.contextWindowTokens !== undefined} THEN ${update.contextWindowTokens ?? null}
          ELSE context_window_tokens
        END,
        max_output_tokens = CASE
          WHEN ${update.maxOutputTokens !== undefined} THEN ${update.maxOutputTokens ?? null}
          ELSE max_output_tokens
        END,
        input_token_price = CASE
          WHEN ${update.inputTokenPrice !== undefined} THEN ${update.inputTokenPrice ?? null}
          ELSE input_token_price
        END,
        cache_read_input_token_price = CASE
          WHEN ${update.cacheReadInputTokenPrice !== undefined}
            THEN ${update.cacheReadInputTokenPrice ?? null}
          ELSE cache_read_input_token_price
        END,
        cache_write_input_token_price = CASE
          WHEN ${update.cacheWriteInputTokenPrice !== undefined}
            THEN ${update.cacheWriteInputTokenPrice ?? null}
          ELSE cache_write_input_token_price
        END,
        output_token_price = CASE
          WHEN ${update.outputTokenPrice !== undefined} THEN ${update.outputTokenPrice ?? null}
          ELSE output_token_price
        END,
        price_per_tokens = CASE
          WHEN ${update.pricePerTokens !== undefined} THEN ${update.pricePerTokens ?? null}
          ELSE price_per_tokens
        END,
        currency = CASE
          WHEN ${update.currency !== undefined} THEN ${update.currency ?? null}
          ELSE currency
        END,
        updated_at = CURRENT_TIMESTAMP
      WHERE id = ${id}
      RETURNING *
    )
    SELECT
      updated.id,
      updated.provider_id,
      providers.name AS provider_name,
      updated.catalog_name,
      updated.name,
      updated.display_name,
      updated.model_type,
      updated.enabled,
      updated.supports_streaming,
      updated.supports_tools,
      updated.supports_vision,
      updated.context_window_tokens,
      updated.max_output_tokens,
      updated.input_token_price,
      updated.cache_read_input_token_price,
      updated.cache_write_input_token_price,
      updated.output_token_price,
      updated.price_per_tokens,
      updated.currency,
      updated.created_at,
      updated.updated_at
    FROM updated
    JOIN providers ON providers.id = updated.provider_id
  `;

  return rows[0] ? model(rows[0]) : null;
}
