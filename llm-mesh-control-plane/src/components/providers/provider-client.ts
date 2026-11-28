import type { Provider } from "@/provider-types";

export type ProviderFormPayload = {
  name: string;
  providerType?: Provider["providerType"];
  baseUrl: string | null;
  credentialReference: string;
  region: string | null;
  enabled: boolean;
  timeoutMs: number | null;
  maxRetries: number;
  settings: Record<string, unknown>;
};

async function responseData<T>(response: Response): Promise<T> {
  const body = (await response.json()) as { data?: T; error?: string };
  if (!response.ok || body.data === undefined) {
    throw new Error(body.error ?? "Provider request failed");
  }

  return body.data;
}

export async function fetchProviders() {
  const response = await fetch("/api/providers", { cache: "no-store" });
  return responseData<Provider[]>(response);
}

export async function saveProvider(providerId: string | null, payload: ProviderFormPayload) {
  const response = await fetch(providerId ? `/api/providers/${providerId}` : "/api/providers", {
    method: providerId ? "PATCH" : "POST",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify(payload),
  });

  return responseData<Provider>(response);
}
