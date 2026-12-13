import type { GatewayClientDetails } from "@/client-types";
import type { AuthenticatedUser } from "@/server/authentication/service";

import {
  assignClientDeveloperRecord,
  deleteClientDeveloperRecord,
  findClientBudgetPolicyRecord,
  findClientRecord,
  insertClientRecord,
  listClientDeveloperRecords,
  listClientModelPermissionRecords,
  listClientRateLimitPolicyRecords,
  listClientRecords,
  replaceClientModelPermissionRecords,
  replaceClientBudgetPolicyRecord,
  replaceClientRateLimitPolicyRecords,
  revokeClientRecord,
} from "./repository";
import type {
  BudgetPolicyUpdate,
  ClientCreate,
  ClientDeveloperUpdate,
  ModelPermissionUpdate,
  RateLimitPolicyUpdate,
} from "./types";

export class ClientNotFoundError extends Error {}
export class ClientAuthorizationError extends Error {}
export class ClientDeveloperNotFoundError extends Error {}

function globalAdmin(user: AuthenticatedUser): boolean {
  return user.role === "admin";
}

async function clientForUser(user: AuthenticatedUser, clientId: string) {
  const client = await findClientRecord(
    clientId,
    user.id,
    globalAdmin(user),
    user.role === "developer",
  );
  if (!client) throw new ClientNotFoundError("Client was not found");
  return client;
}

function requireAdmin(user: AuthenticatedUser) {
  if (!globalAdmin(user)) {
    throw new ClientAuthorizationError("Only the administrator can perform this operation");
  }
}

export function listClients(user: AuthenticatedUser) {
  return listClientRecords(user.id, globalAdmin(user), user.role === "developer");
}

export async function createClient(user: AuthenticatedUser, configuration: ClientCreate) {
  requireAdmin(user);
  return insertClientRecord(configuration);
}

export async function getClient(user: AuthenticatedUser, clientId: string) {
  const client = await clientForUser(user, clientId);
  const [developers, modelPermissions, budgetPolicy, rateLimitPolicies] = await Promise.all([
    listClientDeveloperRecords(clientId),
    listClientModelPermissionRecords(clientId),
    findClientBudgetPolicyRecord(clientId),
    listClientRateLimitPolicyRecords(clientId),
  ]);
  return {
    ...client,
    developers,
    modelPermissions,
    budgetPolicy,
    rateLimitPolicies,
  } satisfies GatewayClientDetails;
}

export async function updateClientModelPermissions(
  user: AuthenticatedUser,
  clientId: string,
  permissions: ModelPermissionUpdate[],
) {
  const client = await clientForUser(user, clientId);
  if (!client.canModify) {
    throw new ClientAuthorizationError(
      "Only the administrator or an assigned developer can change model permissions",
    );
  }
  await replaceClientModelPermissionRecords(clientId, permissions);
  return getClient(user, clientId);
}

async function requireClientModification(user: AuthenticatedUser, clientId: string) {
  const client = await clientForUser(user, clientId);
  if (!client.canModify) {
    throw new ClientAuthorizationError(
      "Only the administrator or an assigned developer can change client policies",
    );
  }
}

export async function updateClientBudgetPolicy(
  user: AuthenticatedUser,
  clientId: string,
  policy: BudgetPolicyUpdate,
) {
  await requireClientModification(user, clientId);
  await replaceClientBudgetPolicyRecord(clientId, policy);
  return getClient(user, clientId);
}

export async function updateClientRateLimitPolicies(
  user: AuthenticatedUser,
  clientId: string,
  policies: RateLimitPolicyUpdate[],
) {
  await requireClientModification(user, clientId);
  await replaceClientRateLimitPolicyRecords(clientId, policies);
  return getClient(user, clientId);
}

export async function assignClientDeveloper(
  user: AuthenticatedUser,
  clientId: string,
  developer: ClientDeveloperUpdate,
) {
  requireAdmin(user);
  await clientForUser(user, clientId);
  if (!(await assignClientDeveloperRecord(clientId, user.issuer, developer.email))) {
    throw new ClientDeveloperNotFoundError(
      "An active developer with this email must sign in before access can be assigned",
    );
  }
  return getClient(user, clientId);
}

export async function removeClientDeveloper(
  user: AuthenticatedUser,
  clientId: string,
  developerUserId: string,
) {
  requireAdmin(user);
  await clientForUser(user, clientId);
  if (!(await deleteClientDeveloperRecord(clientId, developerUserId))) {
    throw new ClientDeveloperNotFoundError("Developer assignment was not found");
  }
  return getClient(user, clientId);
}

export async function revokeClient(user: AuthenticatedUser, clientId: string) {
  requireAdmin(user);
  await clientForUser(user, clientId);
  if (!(await revokeClientRecord(clientId))) {
    throw new ClientNotFoundError("Client was not found");
  }
  return getClient(user, clientId);
}
