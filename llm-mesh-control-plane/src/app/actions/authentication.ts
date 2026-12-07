"use server";

import { signIn, signOut } from "@/auth";

function safeReturnPath(value: FormDataEntryValue | null): string {
  if (typeof value !== "string" || !value.startsWith("/") || value.startsWith("//")) {
    return "/overview";
  }

  return value;
}

export async function login(formData: FormData): Promise<void> {
  await signIn("oidc", { redirectTo: safeReturnPath(formData.get("returnTo")) });
}

export async function logout(): Promise<void> {
  await signOut({ redirectTo: "/login" });
}
