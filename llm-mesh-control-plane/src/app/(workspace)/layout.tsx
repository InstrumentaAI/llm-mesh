import type { ReactNode } from "react";
import { redirect } from "next/navigation";

import { WorkspaceShell } from "@/components/workspace-shell";
import { controlPlaneAccess } from "@/server/authentication/service";

export default async function WorkspaceLayout({ children }: Readonly<{ children: ReactNode }>) {
  const access = await controlPlaneAccess();

  if (access.status === "unauthenticated") {
    redirect("/login");
  }

  if (access.status === "disabled") {
    redirect("/access-denied");
  }

  return <WorkspaceShell user={access.user}>{children}</WorkspaceShell>;
}
