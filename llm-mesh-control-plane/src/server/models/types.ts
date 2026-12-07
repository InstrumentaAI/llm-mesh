import type { ModelType } from "@/model-types";

export type ModelConfiguration = {
  providerId: string;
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
};

export type ModelUpdate = Partial<Omit<ModelConfiguration, "providerId" | "name">>;
