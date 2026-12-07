import { ModelConflictError, ModelProviderNotFoundError } from "./repository";
import { ModelNotFoundError } from "./service";
import { ModelValidationError } from "./validation";

export async function requestJson(request: Request) {
  try {
    return await request.json();
  } catch {
    throw new ModelValidationError("Request body must contain valid JSON");
  }
}

export function modelErrorResponse(error: unknown) {
  if (error instanceof ModelValidationError) {
    return Response.json({ error: error.message }, { status: 400 });
  }
  if (error instanceof ModelNotFoundError || error instanceof ModelProviderNotFoundError) {
    return Response.json({ error: error.message }, { status: 404 });
  }
  if (error instanceof ModelConflictError) {
    return Response.json({ error: error.message }, { status: 409 });
  }

  console.error("Model operation failed", error);
  return Response.json({ error: "Model operation failed" }, { status: 500 });
}
