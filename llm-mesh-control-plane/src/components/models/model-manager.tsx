"use client";

import { useCallback, useEffect, useState } from "react";

import type { Model } from "@/model-types";
import type { Provider } from "@/provider-types";
import { fetchProviders } from "@/components/providers/provider-client";

import { fetchModels } from "./model-client";
import { ModelForm } from "./model-form";
import { ModelTable } from "./model-table";

type ModelManagerProperties = {
  canManage: boolean;
};

export function ModelManager({ canManage }: ModelManagerProperties) {
  const [models, setModels] = useState<Model[]>([]);
  const [providers, setProviders] = useState<Provider[]>([]);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);
  const [selectedModel, setSelectedModel] = useState<Model | null>(null);
  const [formOpen, setFormOpen] = useState(false);

  const loadResources = useCallback(async () => {
    setLoading(true);
    setError(null);
    try {
      const [loadedModels, loadedProviders] = await Promise.all([fetchModels(), fetchProviders()]);
      setModels(loadedModels);
      setProviders(loadedProviders);
    } catch (loadError) {
      setError(loadError instanceof Error ? loadError.message : "Failed to load models");
    } finally {
      setLoading(false);
    }
  }, []);

  useEffect(() => {
    void loadResources();
  }, [loadResources]);

  function openCreateForm() {
    setSelectedModel(null);
    setFormOpen(true);
  }

  function openEditForm(model: Model) {
    setSelectedModel(model);
    setFormOpen(true);
  }

  function closeForm() {
    setFormOpen(false);
    setSelectedModel(null);
  }

  return (
    <main className="page">
      <header className="page-header">
        <div>
          <p className="eyebrow">LLM Mesh</p>
          <h1>Models</h1>
          <p>Manage provider models, catalog names, capabilities, and pricing.</p>
        </div>
        {canManage ? (
          <button
            className="primary-action"
            type="button"
            onClick={openCreateForm}
            disabled={loading || providers.length === 0}
          >
            Add model
          </button>
        ) : null}
      </header>

      <section className="resource-panel" aria-live="polite">
        {loading ? <p className="resource-message">Loading models…</p> : null}
        {!loading && error ? (
          <div className="resource-message error-message">
            <p>{error}</p>
            <button className="secondary-action" type="button" onClick={() => void loadResources()}>
              Try again
            </button>
          </div>
        ) : null}
        {!loading && !error && providers.length === 0 ? (
          <div className="resource-message">
            <h2>No providers configured</h2>
            <p>Add a provider before adding a model.</p>
          </div>
        ) : null}
        {!loading && !error && providers.length > 0 && models.length === 0 ? (
          <div className="resource-message">
            <h2>No models configured</h2>
            <p>Add a model to make it available through the gateway catalog.</p>
          </div>
        ) : null}
        {!loading && !error && models.length > 0 ? (
          <ModelTable models={models} onEdit={canManage ? openEditForm : undefined} />
        ) : null}
      </section>

      {formOpen ? (
        <ModelForm
          key={selectedModel?.id ?? "new"}
          model={selectedModel}
          providers={providers}
          onClose={closeForm}
          onSaved={loadResources}
        />
      ) : null}
    </main>
  );
}
