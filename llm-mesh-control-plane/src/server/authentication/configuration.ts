import "server-only";

export type AuthenticationConfiguration = {
  secret: string;
  issuer: string;
  clientId: string;
  clientSecret: string;
  authorizedEmails: ReadonlySet<string>;
  bootstrapAdminEmails: ReadonlySet<string>;
};

function requiredEnvironmentValue(name: string): string {
  const value = process.env[name]?.trim();

  if (!value) {
    throw new Error(`${name} is required`);
  }

  return value;
}

function emailSet(name: string, required = true): ReadonlySet<string> {
  const value = process.env[name]?.trim();

  if (!value) {
    if (required) {
      throw new Error(`${name} is required`);
    }

    return new Set();
  }

  const emails = value
    .split(",")
    .map((email) => email.trim().toLowerCase())
    .filter(Boolean);

  if (emails.length === 0) {
    throw new Error(`${name} must contain at least one email address`);
  }

  return new Set(emails);
}

export function authenticationConfiguration(): AuthenticationConfiguration {
  const authorizedEmails = emailSet("CONTROL_PLANE_AUTHORIZED_EMAILS");
  const bootstrapAdminEmails = emailSet("CONTROL_PLANE_BOOTSTRAP_ADMIN_EMAILS", false);

  for (const email of bootstrapAdminEmails) {
    if (!authorizedEmails.has(email)) {
      throw new Error("Every bootstrap administrator must also be an authorized email");
    }
  }

  return {
    secret: requiredEnvironmentValue("AUTH_SECRET"),
    issuer: requiredEnvironmentValue("AUTH_OIDC_ISSUER"),
    clientId: requiredEnvironmentValue("AUTH_OIDC_CLIENT_ID"),
    clientSecret: requiredEnvironmentValue("AUTH_OIDC_CLIENT_SECRET"),
    authorizedEmails,
    bootstrapAdminEmails,
  };
}

export function isAuthorizedEmail(email: string | null | undefined): boolean {
  return Boolean(
    email && authenticationConfiguration().authorizedEmails.has(email.trim().toLowerCase()),
  );
}

export function isBootstrapAdmin(email: string): boolean {
  return authenticationConfiguration().bootstrapAdminEmails.has(email.trim().toLowerCase());
}
