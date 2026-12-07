import { ClientManager } from "@/components/clients/client-manager";
import { authenticatedUser } from "@/server/authentication/service";

export default async function ClientsPage() {
  const user = await authenticatedUser();

  return (
    <ClientManager
      canCreate={user?.role === "admin" || user?.role === "developer"}
      globalAdmin={user?.role === "admin"}
    />
  );
}
