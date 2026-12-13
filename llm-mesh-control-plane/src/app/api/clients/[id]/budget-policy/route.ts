import { authorizeControlPlaneRequest } from "@/server/authentication/service";
import { clientErrorResponse, requestJson } from "@/server/clients/http";
import { updateClientBudgetPolicy } from "@/server/clients/service";
import { parseBudgetPolicy, parseClientId } from "@/server/clients/validation";

type ClientRouteContext = { params: Promise<{ id: string }> };

export async function PUT(request: Request, context: ClientRouteContext) {
  const authorization = await authorizeControlPlaneRequest();
  if ("response" in authorization) return authorization.response;

  try {
    const clientId = parseClientId((await context.params).id);
    const policy = parseBudgetPolicy(await requestJson(request));
    return Response.json({
      data: await updateClientBudgetPolicy(authorization.user, clientId, policy),
    });
  } catch (error) {
    return clientErrorResponse(error);
  }
}
