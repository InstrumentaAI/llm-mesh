import { CLIENT_MEMBERSHIP_ROLES, CLIENT_TYPES } from "@/client-types";

import type { ClientCreate, ClientMembershipUpdate, ModelPermissionUpdate } from "./types";

export class ClientValidationError extends Error {}

function object(value: unknown): Record<string, unknown> {
  if (!value || typeof value !== "object" || Array.isArray(value)) {
    throw new ClientValidationError("Request body must be an object");
  }
  return value as Record<string, unknown>;
}

function text(value: unknown, field: string): string {
  if (typeof value !== "string" || !value.trim()) {
    throw new ClientValidationError(`${field} must be a non-empty string`);
  }
  return value.trim();
}

function uuid(value: unknown, field: string): string {
  if (
    typeof value !== "string" ||
    !/^[0-9a-f]{8}-[0-9a-f]{4}-[1-5][0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}$/i.test(
      value,
    )
  ) {
    throw new ClientValidationError(`${field} must be a valid UUID`);
  }
  return value;
}

export function parseClientId(value: string): string {
  return uuid(value, "Client id");
}

export function parseUserId(value: unknown): string {
  return uuid(value, "User id");
}

export function parseClientCreate(value: unknown): ClientCreate {
  const input = object(value);
  const name = text(input.name, "name");

  if (!/^[a-z0-9][a-z0-9_-]*$/.test(name)) {
    throw new ClientValidationError(
      "name must contain only lowercase letters, numbers, underscores, and hyphens",
    );
  }

  if (typeof input.clientType !== "string" || !CLIENT_TYPES.includes(input.clientType as never)) {
    throw new ClientValidationError("clientType must be service, user, or automation");
  }

  let expiresAt: Date | null = null;
  if (input.expiresAt !== null && input.expiresAt !== undefined && input.expiresAt !== "") {
    if (typeof input.expiresAt !== "string" || Number.isNaN(Date.parse(input.expiresAt))) {
      throw new ClientValidationError("expiresAt must be a valid timestamp or null");
    }
    expiresAt = new Date(input.expiresAt);
  }

  return {
    name,
    displayName:
      input.displayName === null || input.displayName === undefined || input.displayName === ""
        ? null
        : text(input.displayName, "displayName"),
    clientType: input.clientType as ClientCreate["clientType"],
    expiresAt,
  };
}

export function parseClientMembership(value: unknown): ClientMembershipUpdate {
  const input = object(value);
  const email = text(input.email, "email").toLowerCase();

  if (!email.includes("@")) {
    throw new ClientValidationError("email must be valid");
  }

  if (
    typeof input.role !== "string" ||
    !CLIENT_MEMBERSHIP_ROLES.includes(input.role as never) ||
    input.role === "owner"
  ) {
    throw new ClientValidationError("role must be developer or viewer");
  }

  return { email, role: input.role as ClientMembershipUpdate["role"] };
}

export function parseModelPermissions(value: unknown): ModelPermissionUpdate[] {
  const input = object(value);

  if (!Array.isArray(input.permissions)) {
    throw new ClientValidationError("permissions must be an array");
  }

  const seen = new Set<string>();
  return input.permissions.map((entry) => {
    const permission = object(entry);
    const modelId = parseUserId(permission.modelId);

    if (seen.has(modelId)) {
      throw new ClientValidationError("permissions cannot contain duplicate models");
    }
    seen.add(modelId);

    if (permission.effect !== "allow" && permission.effect !== "deny") {
      throw new ClientValidationError("permission effect must be allow or deny");
    }

    return { modelId, effect: permission.effect };
  });
}
