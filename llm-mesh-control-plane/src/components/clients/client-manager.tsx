"use client";

import { useCallback, useEffect, useState } from "react";

import type { GatewayClient, GatewayClientDetails } from "@/client-types";
import { fetchModels } from "@/components/models/model-client";
import type { Model } from "@/model-types";

import { createClient, fetchClient, fetchClients } from "./client-client";
import { ClientDetail } from "./client-detail";
import { ClientForm } from "./client-form";
import { ClientTable } from "./client-table";

type ClientManagerProperties = {
  canCreate: boolean;
  globalAdmin: boolean;
};

export function ClientManager({ canCreate, globalAdmin }: ClientManagerProperties) {
  const [clients, setClients] = useState<GatewayClient[]>([]);
  const [models, setModels] = useState<Model[]>([]);
  const [selectedClient, setSelectedClient] = useState<GatewayClientDetails | null>(null);
  const [creating, setCreating] = useState(false);
  const [saving, setSaving] = useState(false);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);
  const [newApiKey, setNewApiKey] = useState<string | null>(null);
  const [apiKeyCopied, setApiKeyCopied] = useState(false);

  const loadResources = useCallback(async () => {
    setLoading(true);
    setError(null);
    try {
      const [loadedClients, loadedModels] = await Promise.all([fetchClients(), fetchModels()]);
      setClients(loadedClients);
      setModels(loadedModels);
    } catch (loadError) {
      setError(loadError instanceof Error ? loadError.message : "Failed to load clients");
    } finally {
      setLoading(false);
    }
  }, []);

  useEffect(() => {
    void loadResources();
  }, [loadResources]);

  async function openClient(client: GatewayClient) {
    setError(null);
    try {
      setSelectedClient(await fetchClient(client.id));
      setCreating(false);
    } catch (loadError) {
      setError(loadError instanceof Error ? loadError.message : "Failed to load client");
    }
  }

  function updateSelected(client: GatewayClientDetails) {
    setSelectedClient(client);
    setClients((current) => current.map((item) => (item.id === client.id ? client : item)));
  }

  return (
    <main className="page">
      <header className="page-header">
        <div>
          <p className="eyebrow">LLM Mesh</p>
          <h1>Clients</h1>
          <p>Manage shared gateway credentials, developer access, and model permissions.</p>
        </div>
        {canCreate ? (
          <button
            className="primary-action"
            type="button"
            onClick={() => {
              setError(null);
              setCreating(true);
              setSelectedClient(null);
            }}
          >
            Create client
          </button>
        ) : null}
      </header>

      {newApiKey ? (
        <section className="credential-banner">
          <div>
            <strong>Copy this API key now.</strong>
            <p>It will not be displayed again.</p>
          </div>
          <code>{newApiKey}</code>
          <button
            className="secondary-action"
            type="button"
            onClick={async () => {
              try {
                await navigator.clipboard.writeText(newApiKey);
                setApiKeyCopied(true);
              } catch {
                setError("Could not copy the API key. Copy it manually before dismissing this message.");
              }
            }}
          >
            {apiKeyCopied ? "Copied" : "Copy"}
          </button>
          <button
            className="secondary-action"
            type="button"
            onClick={() => {
              setNewApiKey(null);
              setApiKeyCopied(false);
            }}
          >
            Dismiss
          </button>
        </section>
      ) : null}

      <section className="resource-panel" aria-live="polite">
        {loading ? <p className="resource-message">Loading clients…</p> : null}
        {!loading && error ? <p className="resource-message error-message">{error}</p> : null}
        {!loading && !error && clients.length === 0 ? (
          <div className="resource-message">
            <h2>No clients configured</h2>
            <p>Create a client for a team or application.</p>
          </div>
        ) : null}
        {!loading && clients.length > 0 ? (
          <ClientTable clients={clients} onSelect={(client) => void openClient(client)} />
        ) : null}
      </section>

      {creating ? (
        <ClientForm
          saving={saving}
          error={error}
          onCancel={() => setCreating(false)}
          onSubmit={async (value) => {
            setSaving(true);
            setError(null);
            try {
              const created = await createClient(value);
              setNewApiKey(created.apiKey);
              setApiKeyCopied(false);
              setCreating(false);
              await loadResources();
              await openClient(created.client);
            } catch (createError) {
              setError(createError instanceof Error ? createError.message : "Failed to create client");
            } finally {
              setSaving(false);
            }
          }}
        />
      ) : null}

      {selectedClient ? (
        <ClientDetail
          key={selectedClient.id}
          client={selectedClient}
          models={models}
          globalAdmin={globalAdmin}
          onChange={updateSelected}
          onClose={() => setSelectedClient(null)}
        />
      ) : null}
    </main>
  );
}
