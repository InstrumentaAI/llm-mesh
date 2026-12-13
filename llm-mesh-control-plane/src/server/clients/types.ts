import type { ClientType } from "@/client-types";

export type ClientCreate = {
  name: string;
  displayName: string | null;
  clientType: ClientType;
  expiresAt: Date | null;
};

export type ClientDeveloperUpdate = {
  email: string;
};

export type ModelPermissionUpdate = {
  modelId: string;
  effect: "allow" | "deny";
};

export type BudgetPolicyUpdate = {
  quota: string;
  periodHours: number;
  enabled: boolean;
} | null;

export type RateLimitPolicyUpdate = {
  limitValue: string;
  windowSeconds: number;
  enabled: boolean;
};
