import { authorizeControlPlaneRequest } from "@/server/authentication/service";
import { clientErrorResponse, requestJson } from "@/server/clients/http";
import { createClient, listClients } from "@/server/clients/service";
import { parseClientCreate } from "@/server/clients/validation";

export const dynamic = "force-dynamic";

export async function GET() {
  const authorization = await authorizeControlPlaneRequest();
  if ("response" in authorization) return authorization.response;

  try {
    return Response.json({ data: await listClients(authorization.user) });
  } catch (error) {
    return clientErrorResponse(error);
  }
}

export async function POST(request: Request) {
  const authorization = await authorizeControlPlaneRequest();
  if ("response" in authorization) return authorization.response;

  try {
    const input = parseClientCreate(await requestJson(request));
    return Response.json({ data: await createClient(authorization.user, input) }, { status: 201 });
  } catch (error) {
    return clientErrorResponse(error);
  }
}
