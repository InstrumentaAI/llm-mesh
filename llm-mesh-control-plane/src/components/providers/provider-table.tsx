"use client";

import { useMemo, useState } from "react";

import type { Provider } from "@/provider-types";
import { providerTypeLabel } from "@/provider-types";

type ProviderTableProps = {
  providers: Provider[];
  onEdit?: (provider: Provider) => void;
};

type SortKey = "name" | "createdAt" | "updatedAt";
type SortDirection = "ascending" | "descending";

const DATE_TIME_FORMAT = new Intl.DateTimeFormat("en-US", {
  year: "numeric",
  month: "short",
  day: "numeric",
  hour: "2-digit",
  minute: "2-digit",
  timeZone: "UTC",
  timeZoneName: "short",
});

export function ProviderTable({ providers, onEdit }: ProviderTableProps) {
  const [sort, setSort] = useState<{ key: SortKey; direction: SortDirection }>({
    key: "name",
    direction: "ascending",
  });

  const sortedProviders = useMemo(() => {
    return [...providers].sort((left, right) => {
      const comparison =
        sort.key === "name"
          ? left.name.localeCompare(right.name, undefined, { sensitivity: "base" })
          : Date.parse(left[sort.key]) - Date.parse(right[sort.key]);
      const orderedComparison = sort.direction === "ascending" ? comparison : -comparison;

      return orderedComparison || left.name.localeCompare(right.name);
    });
  }, [providers, sort]);

  function changeSort(key: SortKey) {
    setSort((current) => {
      if (current.key === key) {
        return {
          key,
          direction: current.direction === "ascending" ? "descending" : "ascending",
        };
      }

      return {
        key,
        direction: key === "name" ? "ascending" : "descending",
      };
    });
  }

  function sortHeader(label: string, key: SortKey) {
    const active = sort.key === key;

    return (
      <th aria-sort={active ? sort.direction : undefined}>
        <button className="table-sort" type="button" onClick={() => changeSort(key)}>
          <span>{label}</span>
          {active ? (
            <span className="sort-order" aria-hidden="true">
              {sort.direction === "ascending" ? "↑" : "↓"}
            </span>
          ) : null}
        </button>
      </th>
    );
  }

  return (
    <div className="table-scroll">
      <table className="resource-table">
        <thead>
          <tr>
            {sortHeader("Name", "name")}
            <th>Type</th>
            <th>Base URL</th>
            <th>Credential reference</th>
            <th>Status</th>
            {sortHeader("Created at", "createdAt")}
            {sortHeader("Updated at", "updatedAt")}
            {onEdit ? <th aria-label="Actions" /> : null}
          </tr>
        </thead>
        <tbody>
          {sortedProviders.map((provider) => (
            <tr key={provider.id}>
              <td className="provider-name">{provider.name}</td>
              <td>{providerTypeLabel(provider.providerType)}</td>
              <td className="muted-cell">{provider.baseUrl ?? "Provider default"}</td>
              <td>
                <code>{provider.credentialReference}</code>
              </td>
              <td>
                <span className={`status-pill ${provider.enabled ? "enabled" : "disabled"}`}>
                  {provider.enabled ? "Activated" : "Deactivated"}
                </span>
              </td>
              <td className="timestamp-cell">
                <time dateTime={provider.createdAt}>
                  {DATE_TIME_FORMAT.format(new Date(provider.createdAt))}
                </time>
              </td>
              <td className="timestamp-cell">
                <time dateTime={provider.updatedAt}>
                  {DATE_TIME_FORMAT.format(new Date(provider.updatedAt))}
                </time>
              </td>
              {onEdit ? (
                <td className="table-action-cell">
                  <button className="table-action" type="button" onClick={() => onEdit(provider)}>
                    Edit
                  </button>
                </td>
              ) : null}
            </tr>
          ))}
        </tbody>
      </table>
    </div>
  );
}
