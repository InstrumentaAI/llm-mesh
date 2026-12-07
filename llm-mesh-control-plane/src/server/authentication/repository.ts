import "server-only";

import { randomUUID } from "node:crypto";

import { database } from "@/server/database";

import type { ControlPlaneRole, ControlPlaneUser } from "./types";

type ControlPlaneUserRow = {
  id: string;
  issuer: string;
  subject: string;
  email: string;
  display_name: string | null;
  role: ControlPlaneRole;
  enabled: boolean;
};

function controlPlaneUser(row: ControlPlaneUserRow): ControlPlaneUser {
  return {
    id: row.id,
    issuer: row.issuer,
    subject: row.subject,
    email: row.email,
    name: row.display_name,
    role: row.role,
    enabled: row.enabled,
  };
}

async function findControlPlaneUser(issuer: string, subject: string) {
  const sql = database();
  const rows = await sql<ControlPlaneUserRow[]>`
    SELECT id, issuer, subject, email, display_name, role, enabled
    FROM control_plane_users
    WHERE issuer = ${issuer} AND subject = ${subject}
    LIMIT 1
  `;

  return rows[0] ? controlPlaneUser(rows[0]) : null;
}

export async function findOrCreateControlPlaneUser(
  identity: Pick<ControlPlaneUser, "issuer" | "subject" | "email" | "name">,
  initialRole: ControlPlaneRole,
) {
  const existingUser = await findControlPlaneUser(identity.issuer, identity.subject);

  if (existingUser) {
    return existingUser;
  }

  const sql = database();
  const rows = await sql<ControlPlaneUserRow[]>`
    INSERT INTO control_plane_users (
      id,
      issuer,
      subject,
      email,
      display_name,
      role
    )
    VALUES (
      ${randomUUID()},
      ${identity.issuer},
      ${identity.subject},
      ${identity.email},
      ${identity.name},
      ${initialRole}
    )
    ON CONFLICT (issuer, subject) DO NOTHING
    RETURNING id, issuer, subject, email, display_name, role, enabled
  `;

  return rows[0]
    ? controlPlaneUser(rows[0])
    : findControlPlaneUser(identity.issuer, identity.subject);
}
