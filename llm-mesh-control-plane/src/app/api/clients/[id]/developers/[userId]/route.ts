import { authorizeControlPlaneRequest } from "@/server/authentication/service";
import { clientErrorResponse } from "@/server/clients/http";
import { removeClientDeveloper } from "@/server/clients/service";
import { parseClientId, parseUserId } from "@/server/clients/validation";

type ClientDeveloperRouteContext = { params: Promise<{ id: string; userId: string }> };

export async function DELETE(_request: Request, context: ClientDeveloperRouteContext) {
  const authorization = await authorizeControlPlaneRequest();
  if ("response" in authorization) return authorization.response;

  try {
    const parameters = await context.params;
    return Response.json({
      data: await removeClientDeveloper(
        authorization.user,
        parseClientId(parameters.id),
        parseUserId(parameters.userId),
      ),
    });
  } catch (error) {
    return clientErrorResponse(error);
  }
}
