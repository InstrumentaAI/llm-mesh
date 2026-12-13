import Image from "next/image";
import { redirect } from "next/navigation";

import { logout } from "@/app/actions/authentication";
import { controlPlaneAccess } from "@/server/authentication/service";

export default async function AccessDeniedPage() {
  const access = await controlPlaneAccess();

  if (access.status === "unauthenticated") {
    redirect("/login");
  }

  if (access.status === "authenticated") {
    redirect("/overview");
  }

  return (
    <main className="login-page">
      <section className="login-card">
        <Image src="/llm-mesh-icon.png" alt="" width={44} height={44} priority />
        <div>
          <p className="eyebrow">LLM Mesh</p>
          <h1>Access denied</h1>
          <p className="login-description">
            Your control-plane account is disabled. Contact an administrator to restore access.
          </p>
        </div>
        <form action={logout}>
          <button className="primary-action login-action" type="submit">
            Sign out
          </button>
        </form>
      </section>
    </main>
  );
}
