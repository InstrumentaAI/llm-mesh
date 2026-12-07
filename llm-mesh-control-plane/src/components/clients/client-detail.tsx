"use client";

import { useMemo, useState } from "react";

import type { GatewayClientDetails } from "@/client-types";
import type { Model } from "@/model-types";

import {
  removeMember,
  revokeClient,
  saveMember,
  saveModelPermissions,
  transferOwnership,
} from "./client-client";

type ClientDetailProperties = {
  client: GatewayClientDetails;
  models: Model[];
  globalAdmin: boolean;
  onChange: (client: GatewayClientDetails) => void;
  onClose: () => void;
};

export function ClientDetail({ client, models, globalAdmin, onChange, onClose }: ClientDetailProperties) {
  const [email, setEmail] = useState("");
  const [memberRole, setMemberRole] = useState<"developer" | "viewer">("developer");
  const [error, setError] = useState<string | null>(null);
  const [saving, setSaving] = useState(false);
  const initialEffects = useMemo(
    () => new Map(client.modelPermissions.map((permission) => [permission.modelId, permission.effect])),
    [client.modelPermissions],
  );
  const [effects, setEffects] = useState(initialEffects);
  const canOwn = globalAdmin || client.membershipRole === "owner";
  const canManageModels = canOwn || client.membershipRole === "developer";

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
    <section className="resource-panel client-editor">
      <div className="section-heading">
        <div>
          <p className="eyebrow">Gateway client</p>
          <h2>{client.displayName || client.name}</h2>
          <p><code>{client.name}</code> · {client.clientType}</p>
        </div>
        <button className="secondary-action" type="button" onClick={onClose}>Close</button>
      </div>
      {error ? <p className="form-error">{error}</p> : null}

      <div className="client-detail-grid">
        <div>
          <h3>Members</h3>
          <ul className="client-member-list">
            {client.members.map((member) => (
              <li key={member.userId}>
                <span>{member.name || member.email}<small>{member.role}</small></span>
                {canOwn && member.role !== "owner" ? (
                  <span className="inline-actions">
                    <button type="button" className="table-action" onClick={() => void operation(() => transferOwnership(client.id, member.userId))}>Make owner</button>
                    <button type="button" className="table-action" onClick={() => void operation(() => removeMember(client.id, member.userId))}>Remove</button>
                  </span>
                ) : null}
              </li>
            ))}
          </ul>
          {canOwn ? (
            <form
              className="inline-form"
              onSubmit={(event) => {
                event.preventDefault();
                void operation(() => saveMember(client.id, email, memberRole)).then(() => setEmail(""));
              }}
            >
              <input type="email" placeholder="Member email" value={email} onChange={(event) => setEmail(event.target.value)} required />
              <select value={memberRole} onChange={(event) => setMemberRole(event.target.value as "developer" | "viewer")}>
                <option value="developer">Developer</option>
                <option value="viewer">Viewer</option>
              </select>
              <button className="secondary-action" type="submit" disabled={saving}>Add member</button>
            </form>
          ) : null}
        </div>

        <div>
          <h3>Model permissions</h3>
          <div className="model-permission-list">
            {models.map((model) => (
              <label key={model.id}>
                <span>{model.catalogName}</span>
                <select
                  value={effects.get(model.id) ?? "none"}
                  disabled={!canManageModels}
                  onChange={(event) => {
                    const next = new Map(effects);
                    const effect = event.target.value;
                    if (effect === "none") next.delete(model.id);
                    else next.set(model.id, effect as "allow" | "deny");
                    setEffects(next);
                  }}
                >
                  <option value="none">No rule</option>
                  <option value="allow">Allow</option>
                  <option value="deny">Deny</option>
                </select>
              </label>
            ))}
          </div>
          {canManageModels ? (
            <button
              className="secondary-action"
              type="button"
              disabled={saving}
              onClick={() => void operation(() => saveModelPermissions(
                client.id,
                [...effects].map(([modelId, effect]) => ({ modelId, effect })),
              ))}
            >
              Save model permissions
            </button>
          ) : null}
        </div>
      </div>

      {canOwn && !client.revokedAt ? (
        <div className="danger-zone">
          <div><h3>Revoke client</h3><p>This immediately prevents its API key from authenticating after gateway configuration reload.</p></div>
          <button className="secondary-action" type="button" disabled={saving} onClick={() => void operation(() => revokeClient(client.id))}>Revoke client</button>
        </div>
      ) : null}
    </section>
  );
}
