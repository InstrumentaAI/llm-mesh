"use client";

import Link from "next/link";
import { useCallback, useEffect, useState } from "react";

import type { OverviewSummary } from "@/overview-types";

import { fetchOverview } from "./overview-client";

type ResourceCardProperties = {
  active: number;
  href: string;
  label: string;
  supportingText: string;
  total: number;
};

function ResourceCard({ active, href, label, supportingText, total }: ResourceCardProperties) {
  const percentage = total === 0 ? 0 : Math.round((active / total) * 100);

  return (
    <Link className="overview-card" href={href}>
      <div className="overview-card-heading">
        <span>{label}</span>
        <span aria-hidden="true">↗</span>
      </div>
      <strong>{active}</strong>
      <p>{supportingText.replace("{total}", String(total))}</p>
      <div className="overview-progress" aria-label={`${active} of ${total} ${label.toLowerCase()}`}>
        <span style={{ width: `${percentage}%` }} />
      </div>
    </Link>
  );
}

type ControlRowProperties = {
  description: string;
  label: string;
  value: number;
};

function ControlRow({ description, label, value }: ControlRowProperties) {
  return (
    <div className="overview-control-row">
      <div>
        <strong>{label}</strong>
        <p>{description}</p>
      </div>
      <span>{value}</span>
    </div>
  );
}

export function OverviewDashboard() {
  const [summary, setSummary] = useState<OverviewSummary | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [loading, setLoading] = useState(true);

  const loadOverview = useCallback(async () => {
    setLoading(true);
    setError(null);
    try {
      setSummary(await fetchOverview());
    } catch (loadError) {
      setError(loadError instanceof Error ? loadError.message : "Failed to load overview");
    } finally {
      setLoading(false);
    }
  }, []);

  useEffect(() => {
    void loadOverview();
  }, [loadOverview]);

  return (
    <main className="page overview-page">
      <header className="page-header">
        <div>
          <p className="eyebrow">LLM Mesh</p>
          <h1>Overview</h1>
          <p>Review the gateway configuration currently managed by this control plane.</p>
        </div>
      </header>

      {loading ? <p className="resource-message overview-loading">Loading overview…</p> : null}

      {!loading && error ? (
        <div className="resource-panel resource-message error-message">
          <p>{error}</p>
          <button className="secondary-action" type="button" onClick={() => void loadOverview()}>
            Try again
          </button>
        </div>
      ) : null}

      {!loading && summary ? (
        <>
          <section className="overview-section" aria-labelledby="resources-heading">
            <div className="overview-section-heading">
              <div>
                <h2 id="resources-heading">Gateway resources</h2>
                <p>Resources that are active and usable by the data plane.</p>
              </div>
            </div>
            <div className="overview-card-grid">
              <ResourceCard
                active={summary.providers.active}
                href="/providers"
                label="Providers"
                supportingText={`{total} configured · ${summary.providers.total - summary.providers.active} inactive`}
                total={summary.providers.total}
              />
              <ResourceCard
                active={summary.models.available}
                href="/models"
                label="Models"
                supportingText={`{total} configured · ${summary.models.total - summary.models.available} unavailable`}
                total={summary.models.total}
              />
              <ResourceCard
                active={summary.clients.active}
                href="/clients"
                label="Clients"
                supportingText={`{total} configured · ${summary.clients.total - summary.clients.active} inactive`}
                total={summary.clients.total}
              />
            </div>
          </section>

          <section className="overview-lower-grid">
            <div className="overview-section overview-controls" aria-labelledby="controls-heading">
              <div className="overview-section-heading">
                <div>
                  <h2 id="controls-heading">Client controls</h2>
                  <p>Configured protections currently available to the gateway.</p>
                </div>
              </div>
              <div className="overview-control-list">
                <ControlRow
                  description={`${summary.controls.tokenQuotas} active policies`}
                  label="Clients with token quota"
                  value={summary.controls.clientsWithTokenQuota}
                />
                <ControlRow
                  description={`${summary.controls.rateLimits} active policies`}
                  label="Clients with rate limits"
                  value={summary.controls.clientsWithRateLimit}
                />
                <ControlRow
                  description={`${summary.controls.modelPermissions} permission records`}
                  label="Clients with model permissions"
                  value={summary.controls.clientsWithModelPermissions}
                />
              </div>
            </div>

            <aside className="overview-section overview-analytics-note">
              <span className="overview-note-label">Analytics scope</span>
              <h2>Configuration, not usage history</h2>
              <p>
                Token and request counters currently live in Redis for enforcement. Historical
                usage, cost, and latency analytics are not stored by the control plane yet.
              </p>
              <Link href="/clients">Review client limits <span aria-hidden="true">→</span></Link>
            </aside>
          </section>
        </>
      ) : null}
    </main>
  );
}
