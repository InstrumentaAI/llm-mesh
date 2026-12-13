import type { OverviewSummary } from "@/overview-types";

export async function fetchOverview(): Promise<OverviewSummary> {
  const response = await fetch("/api/overview", { cache: "no-store" });
  const body = (await response.json()) as { data?: OverviewSummary; error?: string };

  if (!response.ok || !body.data) {
    throw new Error(body.error ?? "Failed to load overview");
  }

  return body.data;
}
