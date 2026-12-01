import type { Provider } from "@/provider-types";

import {
  findProviderRecord,
  insertProviderRecord,
  listProviderRecords,
  updateProviderRecord,
} from "./repository";
import type { ProviderConfiguration, ProviderUpdate } from "./types";

export class ProviderNotFoundError extends Error {}

export async function listProviders() {
  return listProviderRecords();
}

export async function getProvider(id: string) {
  const provider = await findProviderRecord(id);
  if (!provider) {
    throw new ProviderNotFoundError("Provider was not found");
  }

  return provider;
}

export async function createProvider(configuration: ProviderConfiguration) {
  return insertProviderRecord(configuration);
}

export async function updateProvider(id: string, update: ProviderUpdate) {
  const current = await getProvider(id);
  const configuration: ProviderConfiguration = {
    name: update.name ?? current.name,
    providerType: current.providerType,
    baseUrl: update.baseUrl === undefined ? current.baseUrl : update.baseUrl,
    credentialReference: update.credentialReference ?? current.credentialReference,
    region: update.region === undefined ? current.region : update.region,
    enabled: update.enabled ?? current.enabled,
    timeoutMs: update.timeoutMs === undefined ? current.timeoutMs : update.timeoutMs,
    maxRetries: update.maxRetries ?? current.maxRetries,
    settings: update.settings ?? current.settings,
  };

  const updated = await updateProviderRecord(id, configuration);
  if (!updated) {
    throw new ProviderNotFoundError("Provider was not found");
  }

  return updated;
}

export function providerResponse(provider: Provider) {
  return { data: provider };
}
