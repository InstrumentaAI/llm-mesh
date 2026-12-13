import { providerErrorResponse, requestJson } from "@/server/providers/http";
import { createProvider, listProviders, providerResponse } from "@/server/providers/service";
import { parseProviderCreate } from "@/server/providers/validation";
import { authorizeControlPlaneRequest } from "@/server/authentication/service";

export const dynamic = "force-dynamic";

export async function GET() {
  const authorization = await authorizeControlPlaneRequest();

  if ("response" in authorization) {
    return authorization.response;
  }

  try {
    return Response.json({ data: await listProviders() });
  } catch (error) {
    return providerErrorResponse(error);
  }
}

export async function POST(request: Request) {
  const authorization = await authorizeControlPlaneRequest("admin");

  if ("response" in authorization) {
    return authorization.response;
  }

  try {
    const input = parseProviderCreate(await requestJson(request));
    return Response.json(providerResponse(await createProvider(input)), { status: 201 });
  } catch (error) {
    return providerErrorResponse(error);
  }
}
