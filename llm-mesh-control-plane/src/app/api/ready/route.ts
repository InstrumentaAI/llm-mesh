import { authenticationConfiguration } from "@/server/authentication/configuration";
import { database } from "@/server/database";

export const dynamic = "force-dynamic";

export async function GET() {
  try {
    authenticationConfiguration();
    await database()`SELECT 1`;

    return Response.json({ status: "ready" });
  } catch {
    console.error("Control-plane readiness check failed");
    return Response.json({ status: "not_ready" }, { status: 503 });
  }
}
