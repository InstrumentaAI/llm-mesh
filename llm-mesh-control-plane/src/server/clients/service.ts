import type { GatewayClientDetails } from "@/client-types";
import type { AuthenticatedUser } from "@/server/authentication/service";

import {
  assignInitialClientOwnerRecord,
  deleteClientMembershipRecord,
  findClientRecord,
  insertClientRecord,
  listClientMembershipRecords,
  listClientModelPermissionRecords,
  listClientRecords,
  replaceClientModelPermissionRecords,
  revokeClientRecord,
  transferClientOwnershipRecord,
  upsertClientMembershipRecord,
} from "./repository";
import type { ClientCreate, ClientMembershipUpdate, ModelPermissionUpdate } from "./types";

export class ClientNotFoundError extends Error {}
export class ClientAuthorizationError extends Error {}
export class ClientMemberNotFoundError extends Error {}

function globalAdmin(user: AuthenticatedUser): boolean {
  return user.role === "admin";
}

async function clientForUser(user: AuthenticatedUser, clientId: string) {
  const client = await findClientRecord(clientId, user.id);

  if (!client || (!globalAdmin(user) && !client.membershipRole)) {
    throw new ClientNotFoundError("Client was not found");
  }

  return client;
}

async function requireOwner(user: AuthenticatedUser, clientId: string) {
  const client = await clientForUser(user, clientId);

  if (!globalAdmin(user) && client.membershipRole !== "owner") {
    throw new ClientAuthorizationError("Only the client owner can perform this operation");
  }

  return client;
}

export function listClients(user: AuthenticatedUser) {
  return listClientRecords(user.id, globalAdmin(user));
}

export async function createClient(user: AuthenticatedUser, configuration: ClientCreate) {
  if (user.role !== "admin" && user.role !== "developer") {
    throw new ClientAuthorizationError("Only administrators and developers can create clients");
  }

  return insertClientRecord(configuration, user.id);
}

export async function getClient(user: AuthenticatedUser, clientId: string) {
  const client = await clientForUser(user, clientId);
  const [members, modelPermissions] = await Promise.all([
    listClientMembershipRecords(clientId),
    listClientModelPermissionRecords(clientId),
  ]);

  return { ...client, members, modelPermissions } satisfies GatewayClientDetails;
}

export async function updateClientModelPermissions(
  user: AuthenticatedUser,
  clientId: string,
  permissions: ModelPermissionUpdate[],
) {
  const client = await clientForUser(user, clientId);

  if (
    !globalAdmin(user) &&
    client.membershipRole !== "owner" &&
    client.membershipRole !== "developer"
  ) {
    throw new ClientAuthorizationError(
      "Only client owners and developers can change model permissions",
    );
  }

  await replaceClientModelPermissionRecords(clientId, permissions);
  return getClient(user, clientId);
}

export async function addOrUpdateClientMember(
  user: AuthenticatedUser,
  clientId: string,
  membership: ClientMembershipUpdate,
) {
  await requireOwner(user, clientId);
  const updated = await upsertClientMembershipRecord(
    clientId,
    user.issuer,
    membership.email,
    membership.role,
  );

  if (!updated) {
    throw new ClientMemberNotFoundError(
      "The user must sign in to the control plane before they can be added",
    );
  }

  return getClient(user, clientId);
}

export async function removeClientMember(
  user: AuthenticatedUser,
  clientId: string,
  memberUserId: string,
) {
  await requireOwner(user, clientId);

  if (!(await deleteClientMembershipRecord(clientId, memberUserId))) {
    throw new ClientAuthorizationError("The owner cannot be removed from the client");
  }

  return getClient(user, clientId);
}

export async function transferClientOwnership(
  user: AuthenticatedUser,
  clientId: string,
  nextOwnerId: string,
) {
  const client = await requireOwner(user, clientId);
  const members = await listClientMembershipRecords(clientId);
  const owner = members.find((member) => member.role === "owner");

  if (!owner) {
    if (!globalAdmin(user)) {
      throw new ClientMemberNotFoundError("Client owner was not found");
    }

    if (!(await assignInitialClientOwnerRecord(clientId, nextOwnerId))) {
      throw new ClientMemberNotFoundError("The new owner must already be a client member");
    }

    return getClient(user, clientId);
  }

  if (!globalAdmin(user) && owner.userId !== user.id) {
    throw new ClientAuthorizationError("Only the current owner can transfer ownership");
  }

  if (owner.userId === nextOwnerId) {
    return getClient(user, clientId);
  }

  if (!(await transferClientOwnershipRecord(clientId, owner.userId, nextOwnerId))) {
    throw new ClientMemberNotFoundError("The new owner must already be a client member");
  }

  return getClient(user, clientId);
}

export async function revokeClient(user: AuthenticatedUser, clientId: string) {
  await requireOwner(user, clientId);

  if (!(await revokeClientRecord(clientId))) {
    throw new ClientNotFoundError("Client was not found");
  }

  return getClient(user, clientId);
}
