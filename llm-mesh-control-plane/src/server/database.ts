import postgres from "postgres";

let connection: ReturnType<typeof postgres> | undefined;

export function database() {
  const databaseUrl = process.env.DATABASE_URL;

  if (!databaseUrl) {
    throw new Error("DATABASE_URL is required");
  }

  connection ??= postgres(databaseUrl, { max: 5 });
  return connection;
}
