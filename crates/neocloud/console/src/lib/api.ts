import { auth } from "./auth.svelte";

const KEY = "neocloud:token";

export const token = {
  get: () => localStorage.getItem(KEY) ?? "",
  set(value: string) {
    if (value) localStorage.setItem(KEY, value);
    else localStorage.removeItem(KEY);
  },
};

export class ApiError extends Error {
  constructor(public status: number, message: string) {
    super(message);
  }
}

/** Call the node's control API. A 401 opens the token dialog. */
export async function api<T = unknown>(path: string, init: { method?: string; json?: unknown } = {}): Promise<T> {
  const headers: Record<string, string> = {};
  const saved = token.get();
  if (saved) headers.authorization = `Bearer ${saved}`;
  let body: string | undefined;
  if (init.json !== undefined) {
    headers["content-type"] = "application/json";
    body = JSON.stringify(init.json);
  }
  const response = await fetch(path, { method: init.method ?? "GET", headers, body });
  if (response.status === 401) auth.needed = true;
  const text = await response.text();
  let data: unknown = text;
  try { data = text ? JSON.parse(text) : null; } catch { /* plain text */ }
  if (!response.ok) {
    const message = (data as { error?: string } | null)?.error ?? (typeof data === "string" && data ? data : response.statusText);
    throw new ApiError(response.status, message);
  }
  return data as T;
}

export const message = (error: unknown) => (error instanceof Error ? error.message : String(error));
