import { authorizeControlPlaneRequest } from "@/server/authentication/service";
import { clientErrorResponse } from "@/server/clients/http";
import { getClient } from "@/server/clients/service";
import { parseClientId } from "@/server/clients/validation";

type ClientRouteContext = { params: Promise<{ id: string }> };

export const dynamic = "force-dynamic";

export async function GET(_request: Request, context: ClientRouteContext) {
  const authorization = await authorizeControlPlaneRequest();
  if ("response" in authorization) return authorization.response;

  try {
    const clientId = parseClientId((await context.params).id);
    return Response.json({ data: await getClient(authorization.user, clientId) });
  } catch (error) {
    return clientErrorResponse(error);
  }
}
