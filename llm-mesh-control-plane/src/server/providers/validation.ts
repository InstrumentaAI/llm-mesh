import { isSupportedProviderType, type ProviderSettings } from "@/provider-types";

import type { ProviderConfiguration, ProviderUpdate } from "./types";

const ENVIRONMENT_VARIABLE = /^[A-Za-z_][A-Za-z0-9_]*$/;
const UUID = /^[0-9a-f]{8}-[0-9a-f]{4}-[1-5][0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}$/i;
const OPENAI_SETTING_FIELDS = new Set(["api_version"]);

const CREATE_FIELDS = new Set([
  "name",
  "providerType",
  "baseUrl",
  "credentialReference",
  "region",
  "enabled",
  "timeoutMs",
  "maxRetries",
  "settings",
]);

const UPDATE_FIELDS = new Set([
  "name",
  "baseUrl",
  "credentialReference",
  "region",
  "enabled",
  "timeoutMs",
  "maxRetries",
  "settings",
]);

export class ProviderValidationError extends Error {}

function object(value: unknown): Record<string, unknown> {
  if (!value || typeof value !== "object" || Array.isArray(value)) {
    throw new ProviderValidationError("Request body must be a JSON object");
  }

  return value as Record<string, unknown>;
}

function rejectUnknownFields(value: Record<string, unknown>, fields: Set<string>) {
  const unknownField = Object.keys(value).find((field) => !fields.has(field));
  if (unknownField) {
    throw new ProviderValidationError(`Unknown provider field: ${unknownField}`);
  }
}

function requiredString(value: unknown, field: string) {
  if (typeof value !== "string" || !value.trim()) {
    throw new ProviderValidationError(`${field} must be a non-empty string`);
  }

  return value.trim();
}

function providerName(value: unknown) {
  const name = requiredString(value, "name");
  if (name.includes("/")) {
    throw new ProviderValidationError("name cannot contain '/'");
  }

  return name;
}

function nullableString(value: unknown, field: string) {
  if (value === undefined || value === null || value === "") {
    return null;
  }
  if (typeof value !== "string") {
    throw new ProviderValidationError(`${field} must be a string or null`);
  }

  return value.trim() || null;
}

function boolean(value: unknown, field: string, defaultValue?: boolean) {
  if (value === undefined && defaultValue !== undefined) {
    return defaultValue;
  }
  if (typeof value !== "boolean") {
    throw new ProviderValidationError(`${field} must be a boolean`);
  }

  return value;
}

function nonNegativeInteger(value: unknown, field: string, defaultValue?: number) {
  if (value === undefined && defaultValue !== undefined) {
    return defaultValue;
  }
  if (!Number.isInteger(value) || (value as number) < 0) {
    throw new ProviderValidationError(`${field} must be a non-negative integer`);
  }

  return value as number;
}

function nullablePositiveInteger(value: unknown, field: string) {
  if (value === undefined || value === null) {
    return null;
  }
  if (!Number.isInteger(value) || (value as number) <= 0) {
    throw new ProviderValidationError(`${field} must be a positive integer or null`);
  }

  return value as number;
}

function providerSettings(value: unknown): ProviderSettings {
  if (value === undefined) {
    return {};
  }
  if (!value || typeof value !== "object" || Array.isArray(value)) {
    throw new ProviderValidationError("settings must be a JSON object");
  }

  const settings = value as Record<string, unknown>;
  const unknownSetting = Object.keys(settings).find(
    (setting) => !OPENAI_SETTING_FIELDS.has(setting),
  );
  if (unknownSetting) {
    throw new ProviderValidationError(`Unsupported OpenAI setting: ${unknownSetting}`);
  }
  if (settings.api_version !== undefined && typeof settings.api_version !== "string") {
    throw new ProviderValidationError("settings.api_version must be a string");
  }

  return settings as ProviderSettings;
}

function baseUrl(value: unknown) {
  const parsedValue = nullableString(value, "baseUrl");
  if (!parsedValue) {
    return null;
  }

  let parsedUrl: URL;
  try {
    parsedUrl = new URL(parsedValue);
  } catch {
    throw new ProviderValidationError("baseUrl must be a valid URL");
  }

  if (parsedUrl.protocol !== "http:" && parsedUrl.protocol !== "https:") {
    throw new ProviderValidationError("baseUrl must use http or https");
  }

  return parsedValue.replace(/\/+$/, "");
}

function credentialReference(value: unknown) {
  const reference = requiredString(value, "credentialReference");
  if (!ENVIRONMENT_VARIABLE.test(reference)) {
    throw new ProviderValidationError(
      "credentialReference must be a valid environment-variable name",
    );
  }

  return reference;
}

export function parseProviderId(value: string) {
  if (!UUID.test(value)) {
    throw new ProviderValidationError("Provider id must be a valid UUID");
  }

  return value;
}

export function parseProviderCreate(value: unknown): ProviderConfiguration {
  const input = object(value);
  rejectUnknownFields(input, CREATE_FIELDS);

  const providerType = requiredString(input.providerType, "providerType");
  if (!isSupportedProviderType(providerType)) {
    throw new ProviderValidationError(`Unsupported provider type: ${providerType}`);
  }

  return {
    name: providerName(input.name),
    providerType,
    baseUrl: baseUrl(input.baseUrl),
    credentialReference: credentialReference(input.credentialReference),
    region: nullableString(input.region, "region"),
    enabled: boolean(input.enabled, "enabled", true),
    timeoutMs: nullablePositiveInteger(input.timeoutMs, "timeoutMs"),
    maxRetries: nonNegativeInteger(input.maxRetries, "maxRetries", 0),
    settings: providerSettings(input.settings),
  };
}

export function parseProviderUpdate(value: unknown): ProviderUpdate {
  const input = object(value);
  if (Object.hasOwn(input, "providerType")) {
    throw new ProviderValidationError("providerType cannot be changed after creation");
  }
  rejectUnknownFields(input, UPDATE_FIELDS);

  const update: ProviderUpdate = {};
  if (Object.hasOwn(input, "name")) update.name = providerName(input.name);
  if (Object.hasOwn(input, "baseUrl")) update.baseUrl = baseUrl(input.baseUrl);
  if (Object.hasOwn(input, "credentialReference")) {
    update.credentialReference = credentialReference(input.credentialReference);
  }
  if (Object.hasOwn(input, "region")) update.region = nullableString(input.region, "region");
  if (Object.hasOwn(input, "enabled")) update.enabled = boolean(input.enabled, "enabled");
  if (Object.hasOwn(input, "timeoutMs")) {
    update.timeoutMs = nullablePositiveInteger(input.timeoutMs, "timeoutMs");
  }
  if (Object.hasOwn(input, "maxRetries")) {
    update.maxRetries = nonNegativeInteger(input.maxRetries, "maxRetries");
  }
  if (Object.hasOwn(input, "settings")) update.settings = providerSettings(input.settings);

  if (!Object.keys(update).length) {
    throw new ProviderValidationError("At least one provider field must be supplied");
  }

  return update;
}
