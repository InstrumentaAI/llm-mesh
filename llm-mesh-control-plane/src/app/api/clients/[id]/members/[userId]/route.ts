import { authorizeControlPlaneRequest } from "@/server/authentication/service";
import { clientErrorResponse } from "@/server/clients/http";
import { removeClientMember } from "@/server/clients/service";
import { parseClientId, parseUserId } from "@/server/clients/validation";

type ClientMemberRouteContext = { params: Promise<{ id: string; userId: string }> };

export async function DELETE(_request: Request, context: ClientMemberRouteContext) {
  const authorization = await authorizeControlPlaneRequest();
  if ("response" in authorization) return authorization.response;

  try {
    const parameters = await context.params;
    const clientId = parseClientId(parameters.id);
    const userId = parseUserId(parameters.userId);
    return Response.json({
      data: await removeClientMember(authorization.user, clientId, userId),
    });
  } catch (error) {
    return clientErrorResponse(error);
  }
}
