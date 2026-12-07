import { authorizeControlPlaneRequest } from "@/server/authentication/service";
import { clientErrorResponse, requestJson } from "@/server/clients/http";
import { updateClientModelPermissions } from "@/server/clients/service";
import { parseClientId, parseModelPermissions } from "@/server/clients/validation";

type ClientRouteContext = { params: Promise<{ id: string }> };

export async function PUT(request: Request, context: ClientRouteContext) {
  const authorization = await authorizeControlPlaneRequest();
  if ("response" in authorization) return authorization.response;

  try {
    const clientId = parseClientId((await context.params).id);
    const permissions = parseModelPermissions(await requestJson(request));
    return Response.json({
      data: await updateClientModelPermissions(authorization.user, clientId, permissions),
    });
  } catch (error) {
    return clientErrorResponse(error);
  }
}
