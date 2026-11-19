import { ResourcePlaceholder } from "@/components/resource-placeholder";

export default function ProvidersPage() {
  return (
    <ResourcePlaceholder
      title="Providers"
      description="Configure upstream LLM providers and their credential references."
      action="Add provider"
    />
  );
}
