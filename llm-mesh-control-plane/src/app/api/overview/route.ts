import { authorizeControlPlaneRequest } from "@/server/authentication/service";
import { overviewSummary } from "@/server/overview/repository";

export const dynamic = "force-dynamic";

export async function GET() {
  const authorization = await authorizeControlPlaneRequest();

  if ("response" in authorization) {
    return authorization.response;
  }

  try {
    return Response.json({ data: await overviewSummary() });
  } catch (error) {
    console.error("Overview operation failed", error);
    return Response.json({ error: "Overview operation failed" }, { status: 500 });
  }
}
