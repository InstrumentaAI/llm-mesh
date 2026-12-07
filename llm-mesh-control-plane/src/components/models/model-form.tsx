"use client";

import { type FormEvent, useEffect, useRef, useState } from "react";

import { type Model, SUPPORTED_MODEL_TYPES } from "@/model-types";
import type { Provider } from "@/provider-types";

import { saveModel } from "./model-client";

type ModelFormProps = {
  model: Model | null;
  providers: Provider[];
  onClose: () => void;
  onSaved: () => Promise<void>;
};

type ModelFormState = {
  providerId: string;
  name: string;
  displayName: string;
  modelType: Model["modelType"];
  enabled: boolean;
  supportsStreaming: boolean;
  supportsTools: boolean;
  supportsVision: boolean;
  contextWindowTokens: string;
  maxOutputTokens: string;
  inputTokenPrice: string;
  cacheReadInputTokenPrice: string;
  cacheWriteInputTokenPrice: string;
  outputTokenPrice: string;
  pricePerTokens: string;
  currency: string;
};

function formState(model: Model | null, providers: Provider[]): ModelFormState {
  if (!model) {
    return {
      providerId: providers[0]?.id ?? "",
      name: "",
      displayName: "",
      modelType: "chat",
      enabled: true,
      supportsStreaming: false,
      supportsTools: false,
      supportsVision: false,
      contextWindowTokens: "",
      maxOutputTokens: "",
      inputTokenPrice: "",
      cacheReadInputTokenPrice: "",
      cacheWriteInputTokenPrice: "",
      outputTokenPrice: "",
      pricePerTokens: "1000000",
      currency: "USD",
    };
  }

  return {
    providerId: model.providerId,
    name: model.name,
    displayName: model.displayName ?? "",
    modelType: model.modelType,
    enabled: model.enabled,
    supportsStreaming: model.supportsStreaming,
    supportsTools: model.supportsTools,
    supportsVision: model.supportsVision,
    contextWindowTokens: model.contextWindowTokens?.toString() ?? "",
    maxOutputTokens: model.maxOutputTokens?.toString() ?? "",
    inputTokenPrice: model.inputTokenPrice ?? "",
    cacheReadInputTokenPrice: model.cacheReadInputTokenPrice ?? "",
    cacheWriteInputTokenPrice: model.cacheWriteInputTokenPrice ?? "",
    outputTokenPrice: model.outputTokenPrice ?? "",
    pricePerTokens: model.pricePerTokens.toString(),
    currency: model.currency,
  };
}

function nullableNumber(value: string) {
  return value ? Number(value) : null;
}

function nullablePrice(value: string) {
  return value || null;
}

export function ModelForm({ model, providers, onClose, onSaved }: ModelFormProps) {
  const [form, setForm] = useState<ModelFormState>(() => formState(model, providers));
  const [error, setError] = useState<string | null>(null);
  const [saving, setSaving] = useState(false);
  const [closing, setClosing] = useState(false);
  const closeTimer = useRef<ReturnType<typeof setTimeout> | null>(null);

  const selectedProvider = providers.find((provider) => provider.id === form.providerId);
  const catalogPreview =
    model?.catalogName ?? `${selectedProvider?.name ?? "provider"}/${form.name.trim()}`;

  useEffect(() => {
    const previousOverflow = document.body.style.overflow;
    document.body.style.overflow = "hidden";

    return () => {
      document.body.style.overflow = previousOverflow;
      if (closeTimer.current) clearTimeout(closeTimer.current);
    };
  }, []);

  function field<K extends keyof ModelFormState>(name: K, value: ModelFormState[K]) {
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
      await saveModel(model?.id ?? null, {
        ...(model ? {} : { providerId: form.providerId, name: form.name }),
        displayName: form.displayName || null,
        modelType: form.modelType,
        enabled: form.enabled,
        supportsStreaming: form.supportsStreaming,
        supportsTools: form.supportsTools,
        supportsVision: form.supportsVision,
        contextWindowTokens: nullableNumber(form.contextWindowTokens),
        maxOutputTokens: nullableNumber(form.maxOutputTokens),
        inputTokenPrice: nullablePrice(form.inputTokenPrice),
        cacheReadInputTokenPrice: nullablePrice(form.cacheReadInputTokenPrice),
        cacheWriteInputTokenPrice: nullablePrice(form.cacheWriteInputTokenPrice),
        outputTokenPrice: nullablePrice(form.outputTokenPrice),
        pricePerTokens: Number(form.pricePerTokens),
        currency: form.currency,
      });
      await onSaved();
      finishClose();
    } catch (submitError) {
      setError(submitError instanceof Error ? submitError.message : "Failed to save model");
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
        aria-labelledby="model-dialog-title"
        onMouseDown={(event) => event.stopPropagation()}
      >
        <header className="dialog-header">
          <div>
            <p className="eyebrow">Model catalog</p>
            <h2 id="model-dialog-title">{model ? "Edit model" : "Add model"}</h2>
          </div>
          <button className="icon-action" type="button" aria-label="Close" onClick={close}>
            ×
          </button>
        </header>

        <form className="provider-form" onSubmit={submit}>
          <section className="form-section">
            <h3>Identity</h3>

            <label className="form-field">
              <span>Provider</span>
              <select
                required
                value={form.providerId}
                disabled={Boolean(model)}
                onChange={(event) => field("providerId", event.target.value)}
              >
                {providers.map((provider) => (
                  <option key={provider.id} value={provider.id}>
                    {provider.name}{provider.enabled ? "" : " (deactivated)"}
                  </option>
                ))}
              </select>
              {model ? <small>Provider cannot be changed after creation.</small> : null}
            </label>

            <label className="form-field">
              <span>Upstream model name</span>
              <input
                required
                value={form.name}
                disabled={Boolean(model)}
                onChange={(event) => field("name", event.target.value)}
                placeholder="gpt-4o"
                spellCheck={false}
              />
              {model ? <small>Upstream model name cannot be changed after creation.</small> : null}
            </label>

            <label className="form-field">
              <span>Catalog name</span>
              <input value={catalogPreview} disabled readOnly />
              <small>Generated from the provider and upstream model name.</small>
            </label>

            <div className="form-grid">
              <label className="form-field">
                <span>Display name</span>
                <input
                  value={form.displayName}
                  onChange={(event) => field("displayName", event.target.value)}
                  placeholder="Optional"
                />
              </label>

              <label className="form-field">
                <span>Model type</span>
                <select
                  value={form.modelType}
                  onChange={(event) => field("modelType", event.target.value as Model["modelType"])}
                >
                  {SUPPORTED_MODEL_TYPES.map((supportedType) => (
                    <option key={supportedType.value} value={supportedType.value}>
                      {supportedType.label}
                    </option>
                  ))}
                </select>
              </label>
            </div>
          </section>

          <section className="form-section">
            <h3>Capabilities</h3>
            <div className="toggle-grid">
              <label className="toggle-field">
                <input
                  type="checkbox"
                  checked={form.supportsStreaming}
                  onChange={(event) => field("supportsStreaming", event.target.checked)}
                />
                <span><strong>Streaming</strong></span>
              </label>
              <label className="toggle-field">
                <input
                  type="checkbox"
                  checked={form.supportsTools}
                  onChange={(event) => field("supportsTools", event.target.checked)}
                />
                <span><strong>Tools</strong></span>
              </label>
              <label className="toggle-field">
                <input
                  type="checkbox"
                  checked={form.supportsVision}
                  onChange={(event) => field("supportsVision", event.target.checked)}
                />
                <span><strong>Vision</strong></span>
              </label>
            </div>
          </section>

          <section className="form-section">
            <h3>Token limits</h3>
            <div className="form-grid">
              <label className="form-field">
                <span>Context window</span>
                <input
                  type="number"
                  min="1"
                  value={form.contextWindowTokens}
                  onChange={(event) => field("contextWindowTokens", event.target.value)}
                  placeholder="Optional"
                />
              </label>
              <label className="form-field">
                <span>Maximum output</span>
                <input
                  type="number"
                  min="1"
                  value={form.maxOutputTokens}
                  onChange={(event) => field("maxOutputTokens", event.target.value)}
                  placeholder="Optional"
                />
              </label>
            </div>
          </section>

          <section className="form-section">
            <h3>Pricing</h3>
            <div className="form-grid">
              <label className="form-field">
                <span>Input price</span>
                <input
                  inputMode="decimal"
                  value={form.inputTokenPrice}
                  onChange={(event) => field("inputTokenPrice", event.target.value)}
                  placeholder="Optional"
                />
              </label>
              <label className="form-field">
                <span>Output price</span>
                <input
                  inputMode="decimal"
                  value={form.outputTokenPrice}
                  onChange={(event) => field("outputTokenPrice", event.target.value)}
                  placeholder="Optional"
                />
              </label>
              <label className="form-field">
                <span>Cache-read input price</span>
                <input
                  inputMode="decimal"
                  value={form.cacheReadInputTokenPrice}
                  onChange={(event) => field("cacheReadInputTokenPrice", event.target.value)}
                  placeholder="Optional"
                />
              </label>
              <label className="form-field">
                <span>Cache-write input price</span>
                <input
                  inputMode="decimal"
                  value={form.cacheWriteInputTokenPrice}
                  onChange={(event) => field("cacheWriteInputTokenPrice", event.target.value)}
                  placeholder="Optional"
                />
              </label>
              <label className="form-field">
                <span>Price per tokens</span>
                <input
                  required
                  type="number"
                  min="1"
                  value={form.pricePerTokens}
                  onChange={(event) => field("pricePerTokens", event.target.value)}
                />
              </label>
              <label className="form-field">
                <span>Currency</span>
                <input
                  required
                  minLength={3}
                  maxLength={3}
                  value={form.currency}
                  onChange={(event) => field("currency", event.target.value.toUpperCase())}
                />
              </label>
            </div>
            <small className="form-hint">Prices use the selected currency per token unit.</small>
          </section>

          <label className="toggle-field">
            <input
              type="checkbox"
              checked={form.enabled}
              onChange={(event) => field("enabled", event.target.checked)}
            />
            <span>
              <strong>Activate</strong>
              <small>Deactivated models are not published to the gateway catalog.</small>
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
                {saving ? "Saving…" : model ? "Save changes" : "Add model"}
              </button>
            </div>
          </footer>
        </form>
      </section>
    </div>
  );
}
