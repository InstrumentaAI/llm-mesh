export const SUPPORTED_MODEL_TYPES = [
  { value: "chat", label: "Chat completion" },
  { value: "response", label: "Response" },
  { value: "embedding", label: "Embedding" },
  { value: "decision", label: "Decision" },
] as const;

export type ModelType = (typeof SUPPORTED_MODEL_TYPES)[number]["value"];

export type Model = {
  id: string;
  providerId: string;
  providerName: string;
  catalogName: string;
  name: string;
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
  createdAt: string;
  updatedAt: string;
};

export function isSupportedModelType(value: string): value is ModelType {
  return SUPPORTED_MODEL_TYPES.some((modelType) => modelType.value === value);
}

export function modelTypeLabel(modelType: ModelType) {
  return (
    SUPPORTED_MODEL_TYPES.find((supportedType) => supportedType.value === modelType)?.label ??
    modelType
  );
}
