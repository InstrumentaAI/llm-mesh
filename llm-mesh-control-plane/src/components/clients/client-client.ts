import type {
  ClientMembershipRole,
  ClientType,
  GatewayClient,
  GatewayClientDetails,
} from "@/client-types";

async function responseData<T>(response: Response): Promise<T> {
  const body = (await response.json()) as { data?: T; error?: string };
  if (!response.ok || body.data === undefined) {
    throw new Error(body.error ?? "Client request failed");
  }
  return body.data;
}

async function request<T>(url: string, init?: RequestInit) {
  return responseData<T>(await fetch(url, { cache: "no-store", ...init }));
}

export function fetchClients() {
  return request<GatewayClient[]>("/api/clients");
}

export function fetchClient(clientId: string) {
  return request<GatewayClientDetails>(`/api/clients/${clientId}`);
}

export function createClient(payload: {
  name: string;
  displayName: string | null;
  clientType: ClientType;
  expiresAt: string | null;
}) {
  return request<{ client: GatewayClient; apiKey: string }>("/api/clients", {
    method: "POST",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify(payload),
  });
}

export function saveModelPermissions(
  clientId: string,
  permissions: { modelId: string; effect: "allow" | "deny" }[],
) {
  return request<GatewayClientDetails>(`/api/clients/${clientId}/model-permissions`, {
    method: "PUT",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify({ permissions }),
  });
}

export function saveMember(
  clientId: string,
  email: string,
  role: Exclude<ClientMembershipRole, "owner">,
) {
  return request<GatewayClientDetails>(`/api/clients/${clientId}/members`, {
    method: "POST",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify({ email, role }),
  });
}

export function removeMember(clientId: string, userId: string) {
  return request<GatewayClientDetails>(`/api/clients/${clientId}/members/${userId}`, {
    method: "DELETE",
  });
}

export function transferOwnership(clientId: string, userId: string) {
  return request<GatewayClientDetails>(`/api/clients/${clientId}/ownership`, {
    method: "POST",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify({ userId }),
  });
}

export function revokeClient(clientId: string) {
  return request<GatewayClientDetails>(`/api/clients/${clientId}/revoke`, { method: "POST" });
}
