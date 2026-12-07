import { authorizeControlPlaneRequest } from "@/server/authentication/service";
import { clientErrorResponse, requestJson } from "@/server/clients/http";
import { transferClientOwnership } from "@/server/clients/service";
import { parseClientId, parseUserId } from "@/server/clients/validation";

type ClientRouteContext = { params: Promise<{ id: string }> };

export async function POST(request: Request, context: ClientRouteContext) {
  const authorization = await authorizeControlPlaneRequest();
  if ("response" in authorization) return authorization.response;

  try {
    const clientId = parseClientId((await context.params).id);
    const body = (await requestJson(request)) as { userId?: unknown };
    const nextOwnerId = parseUserId(body.userId);
    return Response.json({
      data: await transferClientOwnership(authorization.user, clientId, nextOwnerId),
    });
  } catch (error) {
    return clientErrorResponse(error);
  }
}
