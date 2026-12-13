"use client";

import { useEffect, useMemo, useRef, useState } from "react";

import type { GatewayClientDetails } from "@/client-types";
import type { Model } from "@/model-types";

import {
  assignDeveloper,
  removeDeveloper,
  revokeClient,
  saveBudgetPolicy,
  saveModelPermissions,
  saveRateLimitPolicies,
} from "./client-client";

type ClientDetailProperties = {
  client: GatewayClientDetails;
  models: Model[];
  globalAdmin: boolean;
  onChange: (client: GatewayClientDetails) => void;
  onClose: () => void;
};

function DisclosureChevron({ open }: { open: boolean }) {
  return (
    <svg
      className={`disclosure-chevron${open ? " open" : ""}`}
      viewBox="0 0 20 20"
      aria-hidden="true"
    >
      <path d="m5 7.5 5 5 5-5" />
    </svg>
  );
}

export function ClientDetail({ client, models, globalAdmin, onChange, onClose }: ClientDetailProperties) {
  const [email, setEmail] = useState("");
  const [error, setError] = useState<string | null>(null);
  const [saving, setSaving] = useState(false);
  const [closing, setClosing] = useState(false);
  const closeTimer = useRef<ReturnType<typeof setTimeout> | null>(null);
  const modelPickerRef = useRef<HTMLDivElement | null>(null);
  const initialSelectedModels = useMemo(
    () => new Set(
      client.modelPermissions
        .filter((permission) => permission.effect === "allow")
        .map((permission) => permission.modelId),
    ),
    [client.modelPermissions],
  );
  const [selectedModelIds, setSelectedModelIds] = useState(initialSelectedModels);
  const [quotaOpen, setQuotaOpen] = useState(false);
  const [modelsOpen, setModelsOpen] = useState(false);
  const [quota, setQuota] = useState(client.budgetPolicy?.quota ?? "");
  const [periodHours, setPeriodHours] = useState(
    client.budgetPolicy?.periodHours.toString() ?? "",
  );
  const [budgetEnabled, setBudgetEnabled] = useState(client.budgetPolicy?.enabled ?? true);
  const [rateLimits, setRateLimits] = useState(() =>
    client.rateLimitPolicies.map((policy) => ({
      key: policy.id,
      limitValue: policy.limitValue,
      windowSeconds: policy.windowSeconds.toString(),
      enabled: policy.enabled,
      entering: false,
    })),
  );
  const canManageModels = client.canModify;

  useEffect(() => {
    const previousOverflow = document.body.style.overflow;
    document.body.style.overflow = "hidden";

    return () => {
      document.body.style.overflow = previousOverflow;
      if (closeTimer.current) clearTimeout(closeTimer.current);
    };
  }, []);

  useEffect(() => {
    if (!modelsOpen) return;

    function closeModelPicker(event: MouseEvent) {
      if (!modelPickerRef.current?.contains(event.target as Node)) {
        setModelsOpen(false);
      }
    }

    document.addEventListener("mousedown", closeModelPicker);
    return () => document.removeEventListener("mousedown", closeModelPicker);
  }, [modelsOpen]);

  function close() {
    if (saving || closing) return;

    setClosing(true);
    const delay = window.matchMedia("(prefers-reduced-motion: reduce)").matches ? 0 : 300;
    closeTimer.current = setTimeout(onClose, delay);
  }

  async function operation(action: () => Promise<GatewayClientDetails>) {
    setSaving(true);
    setError(null);
    try {
      onChange(await action());
    } catch (operationError) {
      setError(operationError instanceof Error ? operationError.message : "Client operation failed");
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
        className="provider-dialog client-dialog"
        role="dialog"
        aria-modal="true"
        aria-labelledby="client-detail-title"
        onMouseDown={(event) => event.stopPropagation()}
      >
        <header className="dialog-header">
          <div>
            <p className="eyebrow">Gateway client</p>
            <h2 id="client-detail-title">{client.displayName || client.name}</h2>
            <p><code>{client.name}</code> · {client.clientType}</p>
          </div>
          <button className="icon-action" type="button" aria-label="Close" onClick={close}>×</button>
        </header>

        <div className="client-dialog-content">
          {error ? <p className="form-error">{error}</p> : null}

          <div className="client-detail-grid">
            <div>
              <h3>Client policies</h3>
              <section className="client-policy-section">
                <div className="policy-heading">
                  <div>
                    <strong>Token quota</strong>
                    <p>Maximum tokens consumed during a fixed period.</p>
                  </div>
                  <button
                    className="disclosure-button"
                    type="button"
                    aria-expanded={quotaOpen}
                    onClick={() => setQuotaOpen((open) => !open)}
                  >
                    Configure
                    <DisclosureChevron open={quotaOpen} />
                  </button>
                </div>
                <div className={`disclosure-panel${quotaOpen ? " open" : ""}`}>
                  <div>
                    <div className="disclosure-content">
                      <div className="policy-fields">
                        <label className="form-field">
                          <span>Token quota</span>
                          <input
                            type="number"
                            min="1"
                            value={quota}
                            disabled={!canManageModels}
                            onChange={(event) => setQuota(event.target.value)}
                          />
                        </label>
                        <label className="form-field">
                          <span>Period (hours)</span>
                          <input
                            type="number"
                            min="1"
                            value={periodHours}
                            disabled={!canManageModels}
                            onChange={(event) => setPeriodHours(event.target.value)}
                          />
                        </label>
                        <label className="checkbox-field">
                          <input
                            type="checkbox"
                            checked={budgetEnabled}
                            disabled={!canManageModels}
                            onChange={(event) => setBudgetEnabled(event.target.checked)}
                          />
                          Active
                        </label>
                      </div>
                      {canManageModels ? (
                        <div className="policy-actions">
                          {client.budgetPolicy ? (
                            <button
                              className="table-action"
                              type="button"
                              disabled={saving}
                              onClick={() => void operation(() => saveBudgetPolicy(client.id, null))}
                            >
                              Remove quota
                            </button>
                          ) : null}
                          <button
                            className="secondary-action"
                            type="button"
                            disabled={saving}
                            onClick={() => void operation(() => saveBudgetPolicy(
                              client.id,
                              { quota, periodHours: Number(periodHours), enabled: budgetEnabled },
                            ))}
                          >
                            Save token quota
                          </button>
                        </div>
                      ) : null}
                    </div>
                  </div>
                </div>
              </section>

              <section className="client-policy-section">
                <div className="policy-heading">
                  <div>
                    <strong>Request rate limits</strong>
                    <p>Client-wide request limits for fixed time windows.</p>
                  </div>
                  {canManageModels ? (
                    <button
                      className="icon-action compact-add-action"
                      type="button"
                      aria-label="Add request rate limit"
                      title="Add request rate limit"
                      onClick={() => setRateLimits((current) => [
                        ...current,
                        {
                          key: crypto.randomUUID(),
                          limitValue: "",
                          windowSeconds: "",
                          enabled: true,
                          entering: true,
                        },
                      ])}
                    >
                      +
                    </button>
                  ) : null}
                </div>
                <div className="rate-limit-list">
                  {rateLimits.map((policy) => (
                    <div
                      className={`rate-limit-entry${policy.entering ? " entering" : ""}`}
                      key={policy.key}
                    >
                      <div>
                        <div className="rate-limit-row">
                      <label className="form-field">
                        <span>Requests</span>
                        <input
                          type="number"
                          min="1"
                          value={policy.limitValue}
                          disabled={!canManageModels}
                          onChange={(event) => setRateLimits((current) => current.map((item) =>
                            item.key === policy.key
                              ? { ...item, limitValue: event.target.value }
                              : item
                          ))}
                        />
                      </label>
                      <label className="form-field">
                        <span>Window (seconds)</span>
                        <input
                          type="number"
                          min="1"
                          value={policy.windowSeconds}
                          disabled={!canManageModels}
                          onChange={(event) => setRateLimits((current) => current.map((item) =>
                            item.key === policy.key
                              ? { ...item, windowSeconds: event.target.value }
                              : item
                          ))}
                        />
                      </label>
                      <label className="checkbox-field">
                        <input
                          type="checkbox"
                          checked={policy.enabled}
                          disabled={!canManageModels}
                          onChange={(event) => setRateLimits((current) => current.map((item) =>
                            item.key === policy.key
                              ? { ...item, enabled: event.target.checked }
                              : item
                          ))}
                        />
                        Active
                      </label>
                      {canManageModels ? (
                        <button
                          className="table-action"
                          type="button"
                          onClick={() => setRateLimits((current) =>
                            current.filter((item) => item.key !== policy.key)
                          )}
                        >
                          Remove
                        </button>
                          ) : null}
                        </div>
                      </div>
                    </div>
                  ))}
                  {rateLimits.length === 0 ? <p>No request rate limits configured.</p> : null}
                </div>
                {canManageModels ? (
                  <button
                    className="secondary-action"
                    type="button"
                    disabled={saving}
                    onClick={() => void operation(() => saveRateLimitPolicies(
                      client.id,
                      rateLimits.map(({ limitValue, windowSeconds, enabled }) => ({
                        limitValue,
                        windowSeconds: Number(windowSeconds),
                        enabled,
                      })),
                    ))}
                  >
                    Save rate limits
                  </button>
                ) : null}
              </section>

              <h3>Assigned developers</h3>
              <ul className="client-member-list">
                {client.developers.map((developer) => (
                  <li key={developer.userId}>
                    <span>{developer.name || developer.email}<small>developer</small></span>
                    {globalAdmin ? (
                      <span className="inline-actions">
                        <button type="button" className="table-action" onClick={() => void operation(() => removeDeveloper(client.id, developer.userId))}>Remove</button>
                      </span>
                    ) : null}
                  </li>
                ))}
              </ul>
              {client.developers.length === 0 ? <p>No developers assigned.</p> : null}
              {globalAdmin ? (
                <form
                  className="inline-form"
                  onSubmit={(event) => {
                    event.preventDefault();
                    void operation(() => assignDeveloper(client.id, email)).then(() => setEmail(""));
                  }}
                >
                  <input type="email" placeholder="Developer email" value={email} onChange={(event) => setEmail(event.target.value)} required />
                  <button className="secondary-action" type="submit" disabled={saving}>Assign developer</button>
                </form>
              ) : null}
            </div>

            <div>
              <h3>Model permissions</h3>
              <div className="model-picker" ref={modelPickerRef}>
                <button
                  className="model-picker-trigger"
                  type="button"
                  aria-expanded={modelsOpen}
                  onClick={() => setModelsOpen((open) => !open)}
                >
                  <span>
                    {selectedModelIds.size === 0
                      ? "Select models"
                      : `${selectedModelIds.size} model${selectedModelIds.size === 1 ? "" : "s"} selected`}
                  </span>
                  <DisclosureChevron open={modelsOpen} />
                </button>
                <div className={`model-picker-menu${modelsOpen ? " open" : ""}`}>
                  <div className="model-picker-options">
                    {models.map((model) => (
                      <label key={model.id}>
                        <input
                          type="checkbox"
                          checked={selectedModelIds.has(model.id)}
                          disabled={!canManageModels}
                          onChange={(event) => {
                            const next = new Set(selectedModelIds);
                            if (event.target.checked) next.add(model.id);
                            else next.delete(model.id);
                            setSelectedModelIds(next);
                          }}
                        />
                        <span>{model.catalogName}</span>
                      </label>
                    ))}
                    {models.length === 0 ? <p>No models available.</p> : null}
                  </div>
                </div>
              </div>
              {canManageModels ? (
                <button
                  className="secondary-action"
                  type="button"
                  disabled={saving}
                  onClick={() => void operation(() => saveModelPermissions(
                    client.id,
                    [...selectedModelIds].map((modelId) => ({
                      modelId,
                      effect: "allow" as const,
                    })),
                  ))}
                >
                  Save model permissions
                </button>
              ) : null}
            </div>
          </div>

          {globalAdmin && !client.revokedAt ? (
            <div className="danger-zone">
              <div><h3>Revoke client</h3><p>This immediately prevents its API key from authenticating after gateway configuration reload.</p></div>
              <button className="secondary-action" type="button" disabled={saving} onClick={() => void operation(() => revokeClient(client.id))}>Revoke client</button>
            </div>
          ) : null}
        </div>
      </section>
    </div>
  );
}
