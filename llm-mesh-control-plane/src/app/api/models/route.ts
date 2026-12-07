import { modelErrorResponse, requestJson } from "@/server/models/http";
import { createModel, listModels, modelResponse } from "@/server/models/service";
import { parseModelCreate } from "@/server/models/validation";
import {
  authenticatedUser,
  authenticationRequiredResponse,
} from "@/server/authentication/service";

export const dynamic = "force-dynamic";

export async function GET() {
  if (!(await authenticatedUser())) {
    return authenticationRequiredResponse();
  }

  try {
    return Response.json({ data: await listModels() });
  } catch (error) {
    return modelErrorResponse(error);
  }
}

export async function POST(request: Request) {
  if (!(await authenticatedUser())) {
    return authenticationRequiredResponse();
  }

  try {
    const input = parseModelCreate(await requestJson(request));
    return Response.json(modelResponse(await createModel(input)), { status: 201 });
  } catch (error) {
    return modelErrorResponse(error);
  }
}
