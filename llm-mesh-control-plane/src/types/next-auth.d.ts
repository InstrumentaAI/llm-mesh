import type { DefaultSession } from "next-auth";

declare module "next-auth" {
  interface Session {
    user: DefaultSession["user"] & {
      subject?: string;
      issuer?: string;
    };
  }
}

declare module "next-auth/jwt" {
  interface JWT {
    oidcSubject?: string;
    oidcIssuer?: string;
  }
}
