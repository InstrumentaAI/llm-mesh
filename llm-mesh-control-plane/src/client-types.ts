export const CLIENT_TYPES = ["service", "user", "automation"] as const;
export type ClientType = (typeof CLIENT_TYPES)[number];

export const CLIENT_MEMBERSHIP_ROLES = ["owner", "developer", "viewer"] as const;
export type ClientMembershipRole = (typeof CLIENT_MEMBERSHIP_ROLES)[number];

export type ClientMembership = {
  userId: string;
  email: string;
  name: string | null;
  role: ClientMembershipRole;
};

export type ClientModelPermission = {
  modelId: string;
  catalogName: string;
  effect: "allow" | "deny";
};

export type GatewayClient = {
  id: string;
  name: string;
  displayName: string | null;
  clientType: ClientType;
  status: "active" | "disabled";
  expiresAt: string | null;
  revokedAt: string | null;
  createdAt: string;
  updatedAt: string;
  membershipRole: ClientMembershipRole | null;
};

export type GatewayClientDetails = GatewayClient & {
  members: ClientMembership[];
  modelPermissions: ClientModelPermission[];
};
