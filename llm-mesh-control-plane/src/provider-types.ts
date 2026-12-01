export const SUPPORTED_PROVIDER_TYPES = [
  {
    value: "openai",
    label: "OpenAI",
  },
] as const;

export type ProviderType = (typeof SUPPORTED_PROVIDER_TYPES)[number]["value"];

export type ProviderSettings = {
  api_version?: string;
};

export type Provider = {
  id: string;
  name: string;
  providerType: ProviderType;
  baseUrl: string | null;
  credentialReference: string;
  region: string | null;
  enabled: boolean;
  timeoutMs: number | null;
  maxRetries: number;
  settings: ProviderSettings;
  createdAt: string;
  updatedAt: string;
};

export function isSupportedProviderType(value: string): value is ProviderType {
  return SUPPORTED_PROVIDER_TYPES.some((provider) => provider.value === value);
}

export function providerTypeLabel(providerType: ProviderType) {
  return (
    SUPPORTED_PROVIDER_TYPES.find((provider) => provider.value === providerType)?.label ??
    providerType
  );
}
