import { modelErrorResponse, requestJson } from "@/server/models/http";
import { createModel, listModels, modelResponse } from "@/server/models/service";
import { parseModelCreate } from "@/server/models/validation";

export const dynamic = "force-dynamic";

export async function GET() {
  try {
    return Response.json({ data: await listModels() });
  } catch (error) {
    return modelErrorResponse(error);
  }
}

export async function POST(request: Request) {
  try {
    const input = parseModelCreate(await requestJson(request));
    return Response.json(modelResponse(await createModel(input)), { status: 201 });
  } catch (error) {
    return modelErrorResponse(error);
  }
}
