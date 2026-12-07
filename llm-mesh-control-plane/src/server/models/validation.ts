import { isSupportedModelType } from "@/model-types";

import type { ModelConfiguration, ModelUpdate } from "./types";

const UUID = /^[0-9a-f]{8}-[0-9a-f]{4}-[1-5][0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}$/i;
const DECIMAL = /^(?:0|[1-9][0-9]*)(?:\.[0-9]+)?$/;
const CURRENCY = /^[A-Z]{3}$/;

const CREATE_FIELDS = new Set([
  "providerId",
  "name",
  "displayName",
  "modelType",
  "enabled",
  "supportsStreaming",
  "supportsTools",
  "supportsVision",
  "contextWindowTokens",
  "maxOutputTokens",
  "inputTokenPrice",
  "cacheReadInputTokenPrice",
  "cacheWriteInputTokenPrice",
  "outputTokenPrice",
  "pricePerTokens",
  "currency",
]);

const UPDATE_FIELDS = new Set([
  "displayName",
  "modelType",
  "enabled",
  "supportsStreaming",
  "supportsTools",
  "supportsVision",
  "contextWindowTokens",
  "maxOutputTokens",
  "inputTokenPrice",
  "cacheReadInputTokenPrice",
  "cacheWriteInputTokenPrice",
  "outputTokenPrice",
  "pricePerTokens",
  "currency",
]);

export class ModelValidationError extends Error {}

function object(value: unknown): Record<string, unknown> {
  if (!value || typeof value !== "object" || Array.isArray(value)) {
    throw new ModelValidationError("Request body must be a JSON object");
  }

  return value as Record<string, unknown>;
}

function rejectUnknownFields(value: Record<string, unknown>, fields: Set<string>) {
  const unknownField = Object.keys(value).find((field) => !fields.has(field));
  if (unknownField) {
    throw new ModelValidationError(`Unknown model field: ${unknownField}`);
  }
}

function requiredString(value: unknown, field: string) {
  if (typeof value !== "string" || !value.trim()) {
    throw new ModelValidationError(`${field} must be a non-empty string`);
  }

  return value.trim();
}

function nullableString(value: unknown, field: string) {
  if (value === undefined || value === null || value === "") {
    return null;
  }
  if (typeof value !== "string") {
    throw new ModelValidationError(`${field} must be a string or null`);
  }

  return value.trim() || null;
}

function boolean(value: unknown, field: string, defaultValue?: boolean) {
  if (value === undefined && defaultValue !== undefined) {
    return defaultValue;
  }
  if (typeof value !== "boolean") {
    throw new ModelValidationError(`${field} must be a boolean`);
  }

  return value;
}

function nullablePositiveInteger(value: unknown, field: string) {
  if (value === undefined || value === null) {
    return null;
  }
  if (!Number.isInteger(value) || (value as number) <= 0) {
    throw new ModelValidationError(`${field} must be a positive integer or null`);
  }

  return value as number;
}

function positiveInteger(value: unknown, field: string, defaultValue?: number) {
  if (value === undefined && defaultValue !== undefined) {
    return defaultValue;
  }
  if (!Number.isInteger(value) || (value as number) <= 0) {
    throw new ModelValidationError(`${field} must be a positive integer`);
  }

  return value as number;
}

function nullableDecimal(value: unknown, field: string) {
  if (value === undefined || value === null || value === "") {
    return null;
  }
  if (typeof value !== "string" || !DECIMAL.test(value)) {
    throw new ModelValidationError(`${field} must be a non-negative decimal string or null`);
  }

  return value;
}

function modelType(value: unknown) {
  const type = requiredString(value, "modelType");
  if (!isSupportedModelType(type)) {
    throw new ModelValidationError(`Unsupported model type: ${type}`);
  }

  return type;
}

function currency(value: unknown, defaultValue?: string) {
  const parsedValue =
    value === undefined && defaultValue ? defaultValue : requiredString(value, "currency");
  if (!CURRENCY.test(parsedValue)) {
    throw new ModelValidationError("currency must contain exactly three uppercase letters");
  }

  return parsedValue;
}

export function parseModelId(value: string) {
  if (!UUID.test(value)) {
    throw new ModelValidationError("Model id must be a valid UUID");
  }

  return value;
}

export function parseModelCreate(value: unknown): ModelConfiguration {
  const input = object(value);
  rejectUnknownFields(input, CREATE_FIELDS);

  const providerId = requiredString(input.providerId, "providerId");
  if (!UUID.test(providerId)) {
    throw new ModelValidationError("providerId must be a valid UUID");
  }

  return {
    providerId,
    name: requiredString(input.name, "name"),
    displayName: nullableString(input.displayName, "displayName"),
    modelType: modelType(input.modelType),
    enabled: boolean(input.enabled, "enabled", true),
    supportsStreaming: boolean(input.supportsStreaming, "supportsStreaming", false),
    supportsTools: boolean(input.supportsTools, "supportsTools", false),
    supportsVision: boolean(input.supportsVision, "supportsVision", false),
    contextWindowTokens: nullablePositiveInteger(input.contextWindowTokens, "contextWindowTokens"),
    maxOutputTokens: nullablePositiveInteger(input.maxOutputTokens, "maxOutputTokens"),
    inputTokenPrice: nullableDecimal(input.inputTokenPrice, "inputTokenPrice"),
    cacheReadInputTokenPrice: nullableDecimal(
      input.cacheReadInputTokenPrice,
      "cacheReadInputTokenPrice",
    ),
    cacheWriteInputTokenPrice: nullableDecimal(
      input.cacheWriteInputTokenPrice,
      "cacheWriteInputTokenPrice",
    ),
    outputTokenPrice: nullableDecimal(input.outputTokenPrice, "outputTokenPrice"),
    pricePerTokens: positiveInteger(input.pricePerTokens, "pricePerTokens", 1_000_000),
    currency: currency(input.currency, "USD"),
  };
}

export function parseModelUpdate(value: unknown): ModelUpdate {
  const input = object(value);
  if (Object.hasOwn(input, "providerId") || Object.hasOwn(input, "name")) {
    throw new ModelValidationError("providerId and name cannot be changed after creation");
  }
  rejectUnknownFields(input, UPDATE_FIELDS);

  const update: ModelUpdate = {};
  if (Object.hasOwn(input, "displayName")) {
    update.displayName = nullableString(input.displayName, "displayName");
  }
  if (Object.hasOwn(input, "modelType")) update.modelType = modelType(input.modelType);
  if (Object.hasOwn(input, "enabled")) update.enabled = boolean(input.enabled, "enabled");
  if (Object.hasOwn(input, "supportsStreaming")) {
    update.supportsStreaming = boolean(input.supportsStreaming, "supportsStreaming");
  }
  if (Object.hasOwn(input, "supportsTools")) {
    update.supportsTools = boolean(input.supportsTools, "supportsTools");
  }
  if (Object.hasOwn(input, "supportsVision")) {
    update.supportsVision = boolean(input.supportsVision, "supportsVision");
  }
  if (Object.hasOwn(input, "contextWindowTokens")) {
    update.contextWindowTokens = nullablePositiveInteger(
      input.contextWindowTokens,
      "contextWindowTokens",
    );
  }
  if (Object.hasOwn(input, "maxOutputTokens")) {
    update.maxOutputTokens = nullablePositiveInteger(input.maxOutputTokens, "maxOutputTokens");
  }
  if (Object.hasOwn(input, "inputTokenPrice")) {
    update.inputTokenPrice = nullableDecimal(input.inputTokenPrice, "inputTokenPrice");
  }
  if (Object.hasOwn(input, "cacheReadInputTokenPrice")) {
    update.cacheReadInputTokenPrice = nullableDecimal(
      input.cacheReadInputTokenPrice,
      "cacheReadInputTokenPrice",
    );
  }
  if (Object.hasOwn(input, "cacheWriteInputTokenPrice")) {
    update.cacheWriteInputTokenPrice = nullableDecimal(
      input.cacheWriteInputTokenPrice,
      "cacheWriteInputTokenPrice",
    );
  }
  if (Object.hasOwn(input, "outputTokenPrice")) {
    update.outputTokenPrice = nullableDecimal(input.outputTokenPrice, "outputTokenPrice");
  }
  if (Object.hasOwn(input, "pricePerTokens")) {
    update.pricePerTokens = positiveInteger(input.pricePerTokens, "pricePerTokens");
  }
  if (Object.hasOwn(input, "currency")) update.currency = currency(input.currency);

  if (!Object.keys(update).length) {
    throw new ModelValidationError("At least one model field must be supplied");
  }

  return update;
}
