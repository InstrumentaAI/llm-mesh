import type { Model, ModelType } from "@/model-types";

export type ModelFormPayload = {
  providerId?: string;
  name?: string;
  displayName: string | null;
  modelType: ModelType;
  enabled: boolean;
  supportsStreaming: boolean;
  supportsTools: boolean;
  supportsVision: boolean;
  contextWindowTokens: number | null;
  maxOutputTokens: number | null;
  inputTokenPrice: string | null;
  cacheReadInputTokenPrice: string | null;
  cacheWriteInputTokenPrice: string | null;
  outputTokenPrice: string | null;
  pricePerTokens: number;
  currency: string;
};

async function responseData<T>(response: Response): Promise<T> {
  const body = (await response.json()) as { data?: T; error?: string };
  if (!response.ok || body.data === undefined) {
    throw new Error(body.error ?? "Model request failed");
  }

  return body.data;
}

export async function fetchModels() {
  const response = await fetch("/api/models", { cache: "no-store" });
  return responseData<Model[]>(response);
}

export async function saveModel(modelId: string | null, payload: ModelFormPayload) {
  const response = await fetch(modelId ? `/api/models/${modelId}` : "/api/models", {
    method: modelId ? "PATCH" : "POST",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify(payload),
  });

  return responseData<Model>(response);
}
