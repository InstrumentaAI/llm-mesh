export const CLIENT_TYPES = ["service", "user", "automation"] as const;
export type ClientType = (typeof CLIENT_TYPES)[number];

export type ClientDeveloper = {
  userId: string;
  email: string;
  name: string | null;
};

export type ClientModelPermission = {
  modelId: string;
  catalogName: string;
  effect: "allow" | "deny";
};

export type ClientBudgetPolicy = {
  quota: string;
  periodHours: number;
  enabled: boolean;
};

export type ClientRateLimitPolicy = {
  id: string;
  limitValue: string;
  windowSeconds: number;
  enabled: boolean;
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
  canModify: boolean;
};

export type GatewayClientDetails = GatewayClient & {
  developers: ClientDeveloper[];
  modelPermissions: ClientModelPermission[];
  budgetPolicy: ClientBudgetPolicy | null;
  rateLimitPolicies: ClientRateLimitPolicy[];
};
