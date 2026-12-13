import { ModelManager } from "@/components/models/model-manager";
import { authenticatedUser } from "@/server/authentication/service";

export default async function ModelsPage() {
  const user = await authenticatedUser();

  return <ModelManager canManage={user?.role === "admin"} />;
}
