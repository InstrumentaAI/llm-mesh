"use client";

import type { GatewayClient } from "@/client-types";

type ClientTableProperties = {
  clients: GatewayClient[];
  onSelect: (client: GatewayClient) => void;
};

export function ClientTable({ clients, onSelect }: ClientTableProperties) {
  return (
    <div className="table-scroll">
      <table className="resource-table">
        <thead>
          <tr>
            <th>Name</th>
            <th>Type</th>
            <th>Membership</th>
            <th>Status</th>
            <th aria-label="Actions" />
          </tr>
        </thead>
        <tbody>
          {clients.map((client) => (
            <tr key={client.id}>
              <td className="resource-name">{client.displayName || client.name}</td>
              <td>{client.clientType}</td>
              <td>{client.membershipRole ?? "Global administrator"}</td>
              <td>
                <span className={`status-pill ${client.revokedAt ? "disabled" : "enabled"}`}>
                  {client.revokedAt ? "Revoked" : "Active"}
                </span>
              </td>
              <td className="table-action-cell">
                <button className="table-action" type="button" onClick={() => onSelect(client)}>
                  View
                </button>
              </td>
            </tr>
          ))}
        </tbody>
      </table>
    </div>
  );
}
