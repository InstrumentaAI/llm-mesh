import { authorizationDeniedResponse } from "@/server/authentication/service";

import { ClientDeveloperConflictError, ClientNameConflictError } from "./repository";
import {
  ClientAuthorizationError,
  ClientDeveloperNotFoundError,
  ClientNotFoundError,
} from "./service";
import { ClientValidationError } from "./validation";

export async function requestJson(request: Request) {
  try {
    return await request.json();
  } catch {
    throw new ClientValidationError("Request body must contain valid JSON");
  }
}

export function clientErrorResponse(error: unknown) {
  if (error instanceof ClientValidationError) {
    return Response.json({ error: error.message }, { status: 400 });
  }
  if (error instanceof ClientAuthorizationError) {
    return authorizationDeniedResponse(error.message);
  }
  if (error instanceof ClientNotFoundError || error instanceof ClientDeveloperNotFoundError) {
    return Response.json({ error: error.message }, { status: 404 });
  }
  if (error instanceof ClientNameConflictError || error instanceof ClientDeveloperConflictError) {
    return Response.json({ error: error.message }, { status: 409 });
  }

  console.error("Client operation failed", error);
  return Response.json({ error: "Client operation failed" }, { status: 500 });
}
