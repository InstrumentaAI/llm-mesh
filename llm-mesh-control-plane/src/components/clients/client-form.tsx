"use client";

import { useState } from "react";

import type { ClientType } from "@/client-types";

type ClientFormProperties = {
  saving: boolean;
  onCancel: () => void;
  onSubmit: (value: {
    name: string;
    displayName: string | null;
    clientType: ClientType;
    expiresAt: string | null;
  }) => Promise<void>;
};

export function ClientForm({ saving, onCancel, onSubmit }: ClientFormProperties) {
  const [name, setName] = useState("");
  const [displayName, setDisplayName] = useState("");
  const [clientType, setClientType] = useState<ClientType>("service");
  const [expiresAt, setExpiresAt] = useState("");

  return (
    <section className="resource-panel client-editor">
      <div className="section-heading">
        <div>
          <h2>Create gateway client</h2>
          <p>The API key is displayed only once after creation.</p>
        </div>
      </div>
      <form
        className="stacked-form"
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
        <label>
          Client name
          <input value={name} onChange={(event) => setName(event.target.value)} required />
        </label>
        <label>
          Display name
          <input value={displayName} onChange={(event) => setDisplayName(event.target.value)} />
        </label>
        <label>
          Type
          <select value={clientType} onChange={(event) => setClientType(event.target.value as ClientType)}>
            <option value="service">Service</option>
            <option value="automation">Automation</option>
            <option value="user">User</option>
          </select>
        </label>
        <label>
          Expires at
          <input type="datetime-local" value={expiresAt} onChange={(event) => setExpiresAt(event.target.value)} />
        </label>
        <div className="form-actions">
          <button className="secondary-action" type="button" onClick={onCancel}>Cancel</button>
          <button className="primary-action" type="submit" disabled={saving}>
            {saving ? "Creating…" : "Create client"}
          </button>
        </div>
      </form>
    </section>
  );
}
