import { ProviderManager } from "@/components/providers/provider-manager";
import { authenticatedUser } from "@/server/authentication/service";

export default async function ProvidersPage() {
  const user = await authenticatedUser();

  return <ProviderManager canManage={user?.role === "admin"} />;
}
