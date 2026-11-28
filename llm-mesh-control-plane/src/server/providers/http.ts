import { ProviderNameConflictError } from "./repository";
import { ProviderNotFoundError } from "./service";
import { ProviderValidationError } from "./validation";

export async function requestJson(request: Request) {
  try {
    return await request.json();
  } catch {
    throw new ProviderValidationError("Request body must contain valid JSON");
  }
}

export function providerErrorResponse(error: unknown) {
  if (error instanceof ProviderValidationError) {
    return Response.json({ error: error.message }, { status: 400 });
  }
  if (error instanceof ProviderNotFoundError) {
    return Response.json({ error: error.message }, { status: 404 });
  }
  if (error instanceof ProviderNameConflictError) {
    return Response.json({ error: error.message }, { status: 409 });
  }

  console.error("Provider operation failed", error);
  return Response.json({ error: "Provider operation failed" }, { status: 500 });
}
