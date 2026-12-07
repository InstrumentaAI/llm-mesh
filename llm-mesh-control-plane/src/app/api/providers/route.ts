import { providerErrorResponse, requestJson } from "@/server/providers/http";
import { createProvider, listProviders, providerResponse } from "@/server/providers/service";
import { parseProviderCreate } from "@/server/providers/validation";
import {
  authenticatedUser,
  authenticationRequiredResponse,
} from "@/server/authentication/service";

export const dynamic = "force-dynamic";

export async function GET() {
  if (!(await authenticatedUser())) {
    return authenticationRequiredResponse();
  }

  try {
    return Response.json({ data: await listProviders() });
  } catch (error) {
    return providerErrorResponse(error);
  }
}

export async function POST(request: Request) {
  if (!(await authenticatedUser())) {
    return authenticationRequiredResponse();
  }

  try {
    const input = parseProviderCreate(await requestJson(request));
    return Response.json(providerResponse(await createProvider(input)), { status: 201 });
  } catch (error) {
    return providerErrorResponse(error);
  }
}
