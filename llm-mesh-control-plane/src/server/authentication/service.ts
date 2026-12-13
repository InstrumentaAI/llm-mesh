import "server-only";

import { auth } from "@/auth";
import {
  isAuthorizedEmail,
  isBootstrapAdmin,
} from "@/server/authentication/configuration";
import { findOrCreateControlPlaneUser } from "@/server/authentication/repository";

import type { ControlPlaneUser } from "./types";

export type AuthenticatedUser = ControlPlaneUser;

export type ControlPlaneAccess =
  | { status: "unauthenticated" }
  | { status: "disabled"; user: AuthenticatedUser }
  | { status: "authenticated"; user: AuthenticatedUser };

export async function controlPlaneAccess(): Promise<ControlPlaneAccess> {
  const session = await auth();

  const identity = session?.user;

  if (
    !identity?.email ||
    !identity.issuer ||
    !identity.subject ||
    !isAuthorizedEmail(identity.email)
  ) {
    return { status: "unauthenticated" };
  }

  const user = await findOrCreateControlPlaneUser(
    {
      issuer: identity.issuer,
      subject: identity.subject,
      email: identity.email.trim().toLowerCase(),
      name: identity.name ?? null,
    },
    isBootstrapAdmin(identity.email) ? "admin" : "viewer",
  );

  if (!user) {
    return { status: "unauthenticated" };
  }

  return user.enabled
    ? { status: "authenticated", user }
    : { status: "disabled", user };
}

export async function authenticatedUser(): Promise<AuthenticatedUser | null> {
  const access = await controlPlaneAccess();
  return access.status === "authenticated" ? access.user : null;
}

export function authenticationRequiredResponse(): Response {
  return Response.json(
    { error: "authentication is required" },
    { status: 401 },
  );
}

export function authorizationDeniedResponse(
  message = "you do not have permission to perform this operation",
): Response {
  return Response.json(
    { error: message },
    { status: 403 },
  );
}

export async function authorizeControlPlaneRequest(requiredRole?: "admin") {
  const access = await controlPlaneAccess();

  if (access.status === "unauthenticated") {
    return { response: authenticationRequiredResponse() } as const;
  }

  if (access.status === "disabled") {
    return { response: authorizationDeniedResponse("this control-plane account is disabled") } as const;
  }

  if (requiredRole && access.user.role !== requiredRole) {
    return { response: authorizationDeniedResponse() } as const;
  }

  return { user: access.user } as const;
}
