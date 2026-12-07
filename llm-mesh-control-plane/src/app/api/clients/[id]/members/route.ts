import { authorizeControlPlaneRequest } from "@/server/authentication/service";
import { clientErrorResponse, requestJson } from "@/server/clients/http";
import { addOrUpdateClientMember } from "@/server/clients/service";
import { parseClientId, parseClientMembership } from "@/server/clients/validation";

type ClientRouteContext = { params: Promise<{ id: string }> };

export async function POST(request: Request, context: ClientRouteContext) {
  const authorization = await authorizeControlPlaneRequest();
  if ("response" in authorization) return authorization.response;

  try {
    const clientId = parseClientId((await context.params).id);
    const membership = parseClientMembership(await requestJson(request));
    return Response.json({
      data: await addOrUpdateClientMember(authorization.user, clientId, membership),
    });
  } catch (error) {
    return clientErrorResponse(error);
  }
}
