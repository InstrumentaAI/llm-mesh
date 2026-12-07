import type { ReactNode } from "react";
import { redirect } from "next/navigation";

import { WorkspaceShell } from "@/components/workspace-shell";
import { authenticatedUser } from "@/server/authentication/service";

export default async function WorkspaceLayout({ children }: Readonly<{ children: ReactNode }>) {
  const user = await authenticatedUser();

  if (!user) {
    redirect("/login");
  }

  return <WorkspaceShell user={user}>{children}</WorkspaceShell>;
}
