import { providerErrorResponse, requestJson } from "@/server/providers/http";
import { getProvider, providerResponse, updateProvider } from "@/server/providers/service";
import { parseProviderId, parseProviderUpdate } from "@/server/providers/validation";
import {
  authenticatedUser,
  authenticationRequiredResponse,
} from "@/server/authentication/service";

type ProviderRouteContext = {
  params: Promise<{ id: string }>;
};

export const dynamic = "force-dynamic";

export async function GET(_request: Request, context: ProviderRouteContext) {
  if (!(await authenticatedUser())) {
    return authenticationRequiredResponse();
  }

  try {
    const id = parseProviderId((await context.params).id);
    return Response.json(providerResponse(await getProvider(id)));
  } catch (error) {
    return providerErrorResponse(error);
  }
}

export async function PATCH(request: Request, context: ProviderRouteContext) {
  if (!(await authenticatedUser())) {
    return authenticationRequiredResponse();
  }

  try {
    const id = parseProviderId((await context.params).id);
    const update = parseProviderUpdate(await requestJson(request));
    return Response.json(providerResponse(await updateProvider(id, update)));
  } catch (error) {
    return providerErrorResponse(error);
  }
}
