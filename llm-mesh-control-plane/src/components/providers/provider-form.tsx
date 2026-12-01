"use client";

import { type FormEvent, useEffect, useRef, useState } from "react";

import { type Provider, SUPPORTED_PROVIDER_TYPES } from "@/provider-types";

import { saveProvider } from "./provider-client";

type ProviderFormProps = {
  provider: Provider | null;
  onClose: () => void;
  onSaved: () => Promise<void>;
};

type ProviderFormState = {
  name: string;
  providerType: Provider["providerType"];
  baseUrl: string;
  credentialReference: string;
  region: string;
  enabled: boolean;
  timeoutMs: string;
  maxRetries: string;
  apiVersion: string;
};

const EMPTY_FORM: ProviderFormState = {
  name: "",
  providerType: "openai",
  baseUrl: "",
  credentialReference: "OPENAI_API_KEY",
  region: "",
  enabled: true,
  timeoutMs: "60000",
  maxRetries: "0",
  apiVersion: "",
};

function formState(provider: Provider | null): ProviderFormState {
  if (!provider) {
    return EMPTY_FORM;
  }

  return {
    name: provider.name,
    providerType: provider.providerType,
    baseUrl: provider.baseUrl ?? "",
    credentialReference: provider.credentialReference,
    region: provider.region ?? "",
    enabled: provider.enabled,
    timeoutMs: provider.timeoutMs?.toString() ?? "",
    maxRetries: provider.maxRetries.toString(),
    apiVersion:
      typeof provider.settings.api_version === "string" ? provider.settings.api_version : "",
  };
}

export function ProviderForm({ provider, onClose, onSaved }: ProviderFormProps) {
  const [form, setForm] = useState<ProviderFormState>(() => formState(provider));
  const [error, setError] = useState<string | null>(null);
  const [saving, setSaving] = useState(false);
  const [closing, setClosing] = useState(false);
  const closeTimer = useRef<ReturnType<typeof setTimeout> | null>(null);

  useEffect(() => {
    const previousOverflow = document.body.style.overflow;
    document.body.style.overflow = "hidden";

    return () => {
      document.body.style.overflow = previousOverflow;
      if (closeTimer.current) clearTimeout(closeTimer.current);
    };
  }, []);

  function field<K extends keyof ProviderFormState>(name: K, value: ProviderFormState[K]) {
    setForm((current) => ({ ...current, [name]: value }));
  }

  function finishClose() {
    if (closing) return;

    setClosing(true);
    const delay = window.matchMedia("(prefers-reduced-motion: reduce)").matches ? 0 : 300;
    closeTimer.current = setTimeout(onClose, delay);
  }

  function close() {
    if (!saving) finishClose();
  }

  async function submit(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    setSaving(true);
    setError(null);

    try {
      await saveProvider(provider?.id ?? null, {
        name: form.name,
        baseUrl: form.baseUrl || null,
        credentialReference: form.credentialReference,
        region: form.region || null,
        enabled: form.enabled,
        timeoutMs: form.timeoutMs ? Number(form.timeoutMs) : null,
        maxRetries: Number(form.maxRetries),
        settings: form.apiVersion ? { api_version: form.apiVersion } : {},
        ...(provider ? {} : { providerType: form.providerType }),
      });
      await onSaved();
      finishClose();
    } catch (submitError) {
      setError(submitError instanceof Error ? submitError.message : "Failed to save provider");
    } finally {
      setSaving(false);
    }
  }

  return (
    <div
      className={`dialog-backdrop${closing ? " closing" : ""}`}
      role="presentation"
      onMouseDown={close}
    >
      <section
        className="provider-dialog"
        role="dialog"
        aria-modal="true"
        aria-labelledby="provider-dialog-title"
        onMouseDown={(event) => event.stopPropagation()}
      >
        <header className="dialog-header">
          <div>
            <p className="eyebrow">Provider connection</p>
            <h2 id="provider-dialog-title">{provider ? "Edit provider" : "Add provider"}</h2>
          </div>
          <button className="icon-action" type="button" aria-label="Close" onClick={close}>
            ×
          </button>
        </header>

        <form className="provider-form" onSubmit={submit}>
          <label className="form-field">
            <span>Name</span>
            <input
              required
              value={form.name}
              onChange={(event) => field("name", event.target.value)}
              placeholder="Production OpenAI"
            />
          </label>

          <label className="form-field">
            <span>Provider type</span>
            <select
              value={form.providerType}
              disabled={Boolean(provider)}
              onChange={(event) =>
                field("providerType", event.target.value as Provider["providerType"])
              }
            >
              {SUPPORTED_PROVIDER_TYPES.map((supportedProvider) => (
                <option key={supportedProvider.value} value={supportedProvider.value}>
                  {supportedProvider.label}
                </option>
              ))}
            </select>
            {provider ? <small>Provider type cannot be changed after creation.</small> : null}
          </label>

          <label className="form-field">
            <span>Credential environment variable</span>
            <input
              required
              value={form.credentialReference}
              onChange={(event) => field("credentialReference", event.target.value)}
              placeholder="OPENAI_API_KEY"
              spellCheck={false}
            />
            <small>Only the name is required.</small>
          </label>

          <label className="form-field">
            <span>Base URL</span>
            <input
              type="url"
              value={form.baseUrl}
              onChange={(event) => field("baseUrl", event.target.value)}
              placeholder="https://api.openai.com/v1"
            />
            <small>Leave blank to use the provider default.</small>
          </label>

          <div className="form-grid">
            <label className="form-field">
              <span>Timeout (ms)</span>
              <input
                type="number"
                min="1"
                value={form.timeoutMs}
                onChange={(event) => field("timeoutMs", event.target.value)}
              />
            </label>
            <label className="form-field">
              <span>Maximum retries</span>
              <input
                type="number"
                min="0"
                value={form.maxRetries}
                onChange={(event) => field("maxRetries", event.target.value)}
              />
            </label>
          </div>

          <div className="form-grid">
            <label className="form-field">
              <span>Region</span>
              <input
                value={form.region}
                onChange={(event) => field("region", event.target.value)}
                placeholder="Optional"
              />
            </label>
            <label className="form-field">
              <span>API version</span>
              <input
                value={form.apiVersion}
                onChange={(event) => field("apiVersion", event.target.value)}
                placeholder="Optional"
              />
            </label>
          </div>

          <label className="toggle-field">
            <input
              type="checkbox"
              checked={form.enabled}
              onChange={(event) => field("enabled", event.target.checked)}
            />
            <span>
              <strong>Activate</strong>
              <small>Deactivated providers are not loaded by the gateway.</small>
            </span>
          </label>

          {error ? <p className="form-error">{error}</p> : null}

          <footer className="dialog-actions">
            <span>Gateway propagation can take up to 30 seconds.</span>
            <div>
              <button className="secondary-action" type="button" onClick={close}>
                Cancel
              </button>
              <button className="primary-action" type="submit" disabled={saving}>
                {saving ? "Saving…" : provider ? "Save changes" : "Add provider"}
              </button>
            </div>
          </footer>
        </form>
      </section>
    </div>
  );
}
