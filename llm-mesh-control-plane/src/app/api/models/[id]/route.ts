import { modelErrorResponse, requestJson } from "@/server/models/http";
import { getModel, modelResponse, updateModel } from "@/server/models/service";
import { parseModelId, parseModelUpdate } from "@/server/models/validation";

type ModelRouteContext = {
  params: Promise<{ id: string }>;
};

export const dynamic = "force-dynamic";

export async function GET(_request: Request, context: ModelRouteContext) {
  try {
    const id = parseModelId((await context.params).id);
    return Response.json(modelResponse(await getModel(id)));
  } catch (error) {
    return modelErrorResponse(error);
  }
}

export async function PATCH(request: Request, context: ModelRouteContext) {
  try {
    const id = parseModelId((await context.params).id);
    const update = parseModelUpdate(await requestJson(request));
    return Response.json(modelResponse(await updateModel(id, update)));
  } catch (error) {
    return modelErrorResponse(error);
  }
}
