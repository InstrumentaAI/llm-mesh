import NextAuth from "next-auth";

import {
  authenticationConfiguration,
  isAuthorizedEmail,
} from "@/server/authentication/configuration";

export const { auth, handlers, signIn, signOut } = NextAuth(() => {
  const configuration = authenticationConfiguration();

  return {
    secret: configuration.secret,
    pages: {
      signIn: "/login",
      error: "/login",
    },
    providers: [
      {
        id: "oidc",
        name: "Organization SSO",
        type: "oidc",
        issuer: configuration.issuer,
        clientId: configuration.clientId,
        clientSecret: configuration.clientSecret,
      },
    ],
    session: {
      strategy: "jwt",
      maxAge: 8 * 60 * 60,
    },
    callbacks: {
      signIn({ profile, user }) {
        if (profile?.email_verified === false) {
          return false;
        }

        return isAuthorizedEmail(user.email);
      },
      jwt({ token, profile }) {
        if (profile) {
          token.oidcSubject = profile.sub;
          token.oidcIssuer = configuration.issuer;
        }

        return token;
      },
      session({ session, token }) {
        if (session.user) {
          session.user.subject =
            typeof token.oidcSubject === "string" ? token.oidcSubject : undefined;
          session.user.issuer =
            typeof token.oidcIssuer === "string" ? token.oidcIssuer : undefined;
        }

        return session;
      },
    },
  };
});
