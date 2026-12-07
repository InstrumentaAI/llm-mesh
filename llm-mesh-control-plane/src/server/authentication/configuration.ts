import "server-only";

export type AuthenticationConfiguration = {
  secret: string;
  issuer: string;
  clientId: string;
  clientSecret: string;
  authorizedEmails: ReadonlySet<string>;
};

function requiredEnvironmentValue(name: string): string {
  const value = process.env[name]?.trim();

  if (!value) {
    throw new Error(`${name} is required`);
  }

  return value;
}

function authorizedEmails(): ReadonlySet<string> {
  const emails = requiredEnvironmentValue("CONTROL_PLANE_AUTHORIZED_EMAILS")
    .split(",")
    .map((email) => email.trim().toLowerCase())
    .filter(Boolean);

  if (emails.length === 0) {
    throw new Error("CONTROL_PLANE_AUTHORIZED_EMAILS must contain at least one email address");
  }

  return new Set(emails);
}

export function authenticationConfiguration(): AuthenticationConfiguration {
  return {
    secret: requiredEnvironmentValue("AUTH_SECRET"),
    issuer: requiredEnvironmentValue("AUTH_OIDC_ISSUER"),
    clientId: requiredEnvironmentValue("AUTH_OIDC_CLIENT_ID"),
    clientSecret: requiredEnvironmentValue("AUTH_OIDC_CLIENT_SECRET"),
    authorizedEmails: authorizedEmails(),
  };
}

export function isAuthorizedEmail(email: string | null | undefined): boolean {
  return Boolean(
    email && authenticationConfiguration().authorizedEmails.has(email.trim().toLowerCase()),
  );
}
