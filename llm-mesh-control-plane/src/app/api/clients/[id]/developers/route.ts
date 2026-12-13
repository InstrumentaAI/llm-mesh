import { authorizeControlPlaneRequest } from "@/server/authentication/service";
import { clientErrorResponse, requestJson } from "@/server/clients/http";
import { assignClientDeveloper } from "@/server/clients/service";
import { parseClientDeveloper, parseClientId } from "@/server/clients/validation";

type ClientRouteContext = { params: Promise<{ id: string }> };

export async function POST(request: Request, context: ClientRouteContext) {
  const authorization = await authorizeControlPlaneRequest();
  if ("response" in authorization) return authorization.response;

  try {
    const clientId = parseClientId((await context.params).id);
    const developer = parseClientDeveloper(await requestJson(request));
    return Response.json({
      data: await assignClientDeveloper(authorization.user, clientId, developer),
    });
  } catch (error) {
    return clientErrorResponse(error);
  }
}
