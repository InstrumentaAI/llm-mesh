import type { ClientMembershipRole, ClientType } from "@/client-types";

export type ClientCreate = {
  name: string;
  displayName: string | null;
  clientType: ClientType;
  expiresAt: Date | null;
};

export type ClientMembershipUpdate = {
  email: string;
  role: Exclude<ClientMembershipRole, "owner">;
};

export type ModelPermissionUpdate = {
  modelId: string;
  effect: "allow" | "deny";
};
