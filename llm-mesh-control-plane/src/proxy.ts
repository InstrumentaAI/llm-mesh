import { type NextRequest, NextResponse } from "next/server";

const PUBLIC_PATHS = new Set(["/access-denied", "/login", "/api/health", "/api/ready"]);

function hasSessionCookie(request: NextRequest): boolean {
  return request.cookies.getAll().some(({ name }) => {
    return (
      name.startsWith("authjs.session-token") ||
      name.startsWith("__Secure-authjs.session-token")
    );
  });
}

export function proxy(request: NextRequest) {
  const { pathname } = request.nextUrl;
  const authenticationPath = pathname.startsWith("/api/auth/");
  const publicPath = PUBLIC_PATHS.has(pathname) || authenticationPath;

  if (publicPath) {
    return NextResponse.next();
  }

  // This cookie check is only an optimistic redirect. Pages and API handlers validate the
  // encrypted Auth.js session and authorized-email allowlist before accessing application data.
  if (hasSessionCookie(request)) {
    return NextResponse.next();
  }

  if (pathname.startsWith("/api/")) {
    return Response.json(
      {
        error: {
          type: "authentication_error",
          message: "authentication is required",
        },
      },
      { status: 401 },
    );
  }

  const loginUrl = new URL("/login", request.url);
  loginUrl.searchParams.set("returnTo", `${pathname}${request.nextUrl.search}`);
  return NextResponse.redirect(loginUrl);
}

export const config = {
  matcher: ["/((?!_next/static|_next/image|favicon.ico|llm-mesh-icon.png).*)"],
};
