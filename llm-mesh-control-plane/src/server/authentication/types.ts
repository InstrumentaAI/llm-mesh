export const CONTROL_PLANE_ROLES = ["admin", "developer", "viewer"] as const;

export type ControlPlaneRole = (typeof CONTROL_PLANE_ROLES)[number];

export type ControlPlaneUser = {
  id: string;
  issuer: string;
  subject: string;
  email: string;
  name: string | null;
  role: ControlPlaneRole;
  enabled: boolean;
};
