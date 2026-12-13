import Image from "next/image";
import { redirect } from "next/navigation";

import { login } from "@/app/actions/authentication";
import { controlPlaneAccess } from "@/server/authentication/service";

type LoginPageProperties = {
  searchParams: Promise<{ error?: string; returnTo?: string }>;
};

export default async function LoginPage({ searchParams }: LoginPageProperties) {
  const access = await controlPlaneAccess();

  if (access.status === "authenticated") {
    redirect("/overview");
  }

  if (access.status === "disabled") {
    redirect("/access-denied");
  }

  const { error, returnTo } = await searchParams;

  return (
    <main className="login-page">
      <section className="login-card">
        <Image src="/llm-mesh-icon.png" alt="" width={44} height={44} priority />
        <div>
          <p className="eyebrow">LLM Mesh</p>
          <h1>Control plane</h1>
          <p className="login-description">
            Sign in with your organization account to manage gateway configuration.
          </p>
        </div>
        {error ? (
          <p className="form-error">Your account is not authorized to access this control plane.</p>
        ) : null}
        <form action={login}>
          <input name="returnTo" type="hidden" value={returnTo || "/overview"} />
          <button className="primary-action login-action" type="submit">
            Sign in with SSO
          </button>
        </form>
      </section>
    </main>
  );
}
