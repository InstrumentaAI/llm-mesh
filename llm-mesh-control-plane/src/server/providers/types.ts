import type { ProviderSettings, ProviderType } from "@/provider-types";

export type ProviderConfiguration = {
  name: string;
  providerType: ProviderType;
  baseUrl: string | null;
  credentialReference: string;
  region: string | null;
  enabled: boolean;
  timeoutMs: number | null;
  maxRetries: number;
  settings: ProviderSettings;
};

export type ProviderUpdate = Partial<Omit<ProviderConfiguration, "providerType">>;
