import "server-only";

import type { Session } from "next-auth";

import { auth } from "@/auth";
import { isAuthorizedEmail } from "@/server/authentication/configuration";

export type AuthenticatedUser = Session["user"];

export async function authenticatedUser(): Promise<AuthenticatedUser | null> {
  const session = await auth();

  if (!session?.user || !isAuthorizedEmail(session.user.email)) {
    return null;
  }

  return session.user;
}

export function authenticationRequiredResponse(): Response {
  return Response.json(
    {
      error: {
        type: "authentication_error",
        message: "authentication is required",
      },
    },
    { status: 401 },
  );
}
