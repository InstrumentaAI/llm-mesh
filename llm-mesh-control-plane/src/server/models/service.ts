import type { Model } from "@/model-types";

import {
  findModelRecord,
  insertModelRecord,
  listModelRecords,
  updateModelRecord,
} from "./repository";
import type { ModelConfiguration, ModelUpdate } from "./types";

export class ModelNotFoundError extends Error {}

export async function listModels() {
  return listModelRecords();
}

export async function getModel(id: string) {
  const model = await findModelRecord(id);
  if (!model) {
    throw new ModelNotFoundError("Model was not found");
  }

  return model;
}

export async function createModel(configuration: ModelConfiguration) {
  return insertModelRecord(configuration);
}

export async function updateModel(id: string, update: ModelUpdate) {
  const updated = await updateModelRecord(id, update);
  if (!updated) {
    throw new ModelNotFoundError("Model was not found");
  }

  return updated;
}

export function modelResponse(model: Model) {
  return { data: model };
}
