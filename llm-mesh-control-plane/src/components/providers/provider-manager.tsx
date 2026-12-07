"use client";

import { useCallback, useEffect, useState } from "react";

import type { Provider } from "@/provider-types";

import { fetchProviders } from "./provider-client";
import { ProviderForm } from "./provider-form";
import { ProviderTable } from "./provider-table";

type ProviderManagerProperties = {
  canManage: boolean;
};

export function ProviderManager({ canManage }: ProviderManagerProperties) {
  const [providers, setProviders] = useState<Provider[]>([]);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);
  const [selectedProvider, setSelectedProvider] = useState<Provider | null>(null);
  const [formOpen, setFormOpen] = useState(false);

  const loadProviders = useCallback(async () => {
    setLoading(true);
    setError(null);
    try {
      setProviders(await fetchProviders());
    } catch (loadError) {
      setError(loadError instanceof Error ? loadError.message : "Failed to load providers");
    } finally {
      setLoading(false);
    }
  }, []);

  useEffect(() => {
    void loadProviders();
  }, [loadProviders]);

  function openCreateForm() {
    setSelectedProvider(null);
    setFormOpen(true);
  }

  function openEditForm(provider: Provider) {
    setSelectedProvider(provider);
    setFormOpen(true);
  }

  function closeForm() {
    setFormOpen(false);
    setSelectedProvider(null);
  }

  return (
    <main className="page">
      <header className="page-header">
        <div>
          <p className="eyebrow">LLM Mesh</p>
          <h1>Providers</h1>
          <p>Configure upstream provider connections and their credential references.</p>
        </div>
        {canManage ? (
          <button className="primary-action" type="button" onClick={openCreateForm}>
            Add provider
          </button>
        ) : null}
      </header>

      <section className="resource-panel" aria-live="polite">
        {loading ? <p className="resource-message">Loading providers…</p> : null}
        {!loading && error ? (
          <div className="resource-message error-message">
            <p>{error}</p>
            <button className="secondary-action" type="button" onClick={() => void loadProviders()}>
              Try again
            </button>
          </div>
        ) : null}
        {!loading && !error && providers.length === 0 ? (
          <div className="resource-message">
            <h2>No providers configured</h2>
            <p>Add an OpenAI provider connection to make models available to the gateway.</p>
          </div>
        ) : null}
        {!loading && !error && providers.length > 0 ? (
          <ProviderTable providers={providers} onEdit={canManage ? openEditForm : undefined} />
        ) : null}
      </section>

      {formOpen ? (
        <ProviderForm
          key={selectedProvider?.id ?? "new"}
          provider={selectedProvider}
          onClose={closeForm}
          onSaved={loadProviders}
        />
      ) : null}
    </main>
  );
}
