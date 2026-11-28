import type { Provider } from "@/provider-types";
import { providerTypeLabel } from "@/provider-types";

type ProviderTableProps = {
  providers: Provider[];
  onEdit: (provider: Provider) => void;
};

export function ProviderTable({ providers, onEdit }: ProviderTableProps) {
  return (
    <div className="table-scroll">
      <table className="resource-table">
        <thead>
          <tr>
            <th>Name</th>
            <th>Type</th>
            <th>Base URL</th>
            <th>Credential reference</th>
            <th>Status</th>
            <th aria-label="Actions" />
          </tr>
        </thead>
        <tbody>
          {providers.map((provider) => (
            <tr key={provider.id}>
              <td className="provider-name">{provider.name}</td>
              <td>{providerTypeLabel(provider.providerType)}</td>
              <td className="muted-cell">{provider.baseUrl ?? "Provider default"}</td>
              <td>
                <code>{provider.credentialReference}</code>
              </td>
              <td>
                <span className={`status-pill ${provider.enabled ? "enabled" : "disabled"}`}>
                  {provider.enabled ? "Enabled" : "Disabled"}
                </span>
              </td>
              <td className="table-action-cell">
                <button className="table-action" type="button" onClick={() => onEdit(provider)}>
                  Edit
                </button>
              </td>
            </tr>
          ))}
        </tbody>
      </table>
    </div>
  );
}
