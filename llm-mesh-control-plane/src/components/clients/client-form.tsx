"use client";

import { useEffect, useRef, useState } from "react";

import type { ClientType } from "@/client-types";

type ClientFormProperties = {
  saving: boolean;
  error: string | null;
  onCancel: () => void;
  onSubmit: (value: {
    name: string;
    displayName: string | null;
    clientType: ClientType;
    expiresAt: string | null;
  }) => Promise<void>;
};

export function ClientForm({ saving, error, onCancel, onSubmit }: ClientFormProperties) {
  const [name, setName] = useState("");
  const [displayName, setDisplayName] = useState("");
  const [clientType, setClientType] = useState<ClientType>("service");
  const [expiresAt, setExpiresAt] = useState("");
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

  function close() {
    if (saving || closing) return;

    setClosing(true);
    const delay = window.matchMedia("(prefers-reduced-motion: reduce)").matches ? 0 : 300;
    closeTimer.current = setTimeout(onCancel, delay);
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
        aria-labelledby="client-dialog-title"
        onMouseDown={(event) => event.stopPropagation()}
      >
        <header className="dialog-header">
          <div>
            <p className="eyebrow">Gateway client</p>
            <h2 id="client-dialog-title">Create client</h2>
          </div>
          <button className="icon-action" type="button" aria-label="Close" onClick={close}>
            ×
          </button>
        </header>

        <form
          className="provider-form"
          onSubmit={(event) => {
            event.preventDefault();
            void onSubmit({
              name,
              displayName: displayName.trim() || null,
              clientType,
              expiresAt: expiresAt ? new Date(expiresAt).toISOString() : null,
            });
          }}
        >
          <p>The API key is displayed only once after creation.</p>
          {error ? <p className="form-error">{error}</p> : null}

          <label className="form-field">
            <span>Client name</span>
            <input value={name} onChange={(event) => setName(event.target.value)} required />
          </label>
          <label className="form-field">
            <span>Display name</span>
            <input value={displayName} onChange={(event) => setDisplayName(event.target.value)} />
          </label>
          <label className="form-field">
            <span>Type</span>
            <select value={clientType} onChange={(event) => setClientType(event.target.value as ClientType)}>
              <option value="service">Service</option>
              <option value="automation">Automation</option>
              <option value="user">User</option>
            </select>
          </label>
          <label className="form-field">
            <span>Expires at</span>
            <input type="datetime-local" value={expiresAt} onChange={(event) => setExpiresAt(event.target.value)} />
          </label>
          <div className="form-actions">
            <button className="secondary-action" type="button" onClick={close}>Cancel</button>
            <button className="primary-action" type="submit" disabled={saving}>
              {saving ? "Creating…" : "Create client"}
            </button>
          </div>
        </form>
      </section>
    </div>
  );
}
