"use client";

import { useMemo, useState } from "react";

import type { Model } from "@/model-types";
import { modelTypeLabel } from "@/model-types";

type ModelTableProps = {
  models: Model[];
  onEdit?: (model: Model) => void;
};

type SortKey = "catalogName" | "providerName" | "createdAt" | "updatedAt";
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

function capabilities(model: Model) {
  return [
    model.supportsStreaming ? "Streaming" : null,
    model.supportsTools ? "Tools" : null,
    model.supportsVision ? "Vision" : null,
  ]
    .filter(Boolean)
    .join(", ");
}

export function ModelTable({ models, onEdit }: ModelTableProps) {
  const [sort, setSort] = useState<{ key: SortKey; direction: SortDirection }>({
    key: "catalogName",
    direction: "ascending",
  });

  const sortedModels = useMemo(() => {
    return [...models].sort((left, right) => {
      const comparison =
        sort.key === "createdAt" || sort.key === "updatedAt"
          ? Date.parse(left[sort.key]) - Date.parse(right[sort.key])
          : left[sort.key].localeCompare(right[sort.key], undefined, { sensitivity: "base" });
      const orderedComparison = sort.direction === "ascending" ? comparison : -comparison;

      return orderedComparison || left.catalogName.localeCompare(right.catalogName);
    });
  }, [models, sort]);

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
        direction: key === "createdAt" || key === "updatedAt" ? "descending" : "ascending",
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
            {sortHeader("Catalog name", "catalogName")}
            {sortHeader("Provider", "providerName")}
            <th>Upstream model</th>
            <th>Type</th>
            <th>Capabilities</th>
            <th>Status</th>
            {sortHeader("Created at", "createdAt")}
            {sortHeader("Updated at", "updatedAt")}
            {onEdit ? <th aria-label="Actions" /> : null}
          </tr>
        </thead>
        <tbody>
          {sortedModels.map((model) => (
            <tr key={model.id}>
              <td className="resource-name">
                <code>{model.catalogName}</code>
              </td>
              <td>{model.providerName}</td>
              <td className="muted-cell">{model.name}</td>
              <td>{modelTypeLabel(model.modelType)}</td>
              <td className="muted-cell">{capabilities(model) || "—"}</td>
              <td>
                <span className={`status-pill ${model.enabled ? "enabled" : "disabled"}`}>
                  {model.enabled ? "Activated" : "Deactivated"}
                </span>
              </td>
              <td className="timestamp-cell">
                <time dateTime={model.createdAt}>
                  {DATE_TIME_FORMAT.format(new Date(model.createdAt))}
                </time>
              </td>
              <td className="timestamp-cell">
                <time dateTime={model.updatedAt}>
                  {DATE_TIME_FORMAT.format(new Date(model.updatedAt))}
                </time>
              </td>
              {onEdit ? (
                <td className="table-action-cell">
                  <button className="table-action" type="button" onClick={() => onEdit(model)}>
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
