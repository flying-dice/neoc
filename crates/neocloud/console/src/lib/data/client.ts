import { auth } from "./auth.svelte";
import { readStorage, writeStorage } from "./storage";

type Init = { method?: string } & (
  { json?: unknown; package?: never } | { json?: never; package: File }
);
/** Replaces the network: Storybook installs a fake control API here. */
export type Transport = (path: string, init: Init) => Promise<unknown>;
let transport: Transport | null = null;
export const setTransport = (next: Transport | null) => { transport = next; };

const KEY = "neocloud:token";

export const token = {
  get: () => readStorage(KEY) ?? "",
  set: (value: string) => { writeStorage(KEY, value); },
};

export class ApiError extends Error {
  constructor(public status: number, message: string) {
    super(message);
  }
}

/** The node answered, but not with what the control API promises (an HTML page from a proxy, `{}`, the wrong field types). */
class BadResponseError extends ApiError {}

type Kind = "array" | "object" | "string" | "number";
/** The fields a caller reads from a response, by kind; a nested shape checks an object's own fields. */
export type Shape = { [field: string]: Kind | Shape };

const isObject = (value: unknown): value is Record<string, unknown> => typeof value === "object" && value !== null && !Array.isArray(value);
const kindOf = (value: unknown): Kind | "other" =>
  Array.isArray(value) ? "array" : isObject(value) ? "object" : typeof value === "string" ? "string" : typeof value === "number" ? "number" : "other";

function mismatch(value: unknown, shape: Shape, where = ""): string | null {
  if (!isObject(value)) return `${where || "the body"} is ${kindOf(value)}, not an object`;
  for (const [field, expected] of Object.entries(shape)) {
    const found = value[field];
    const name = `${where}${field}`;
    if (typeof expected === "string") {
      if (kindOf(found) !== expected) return `${name} is ${found === undefined ? "missing" : kindOf(found)}, expected ${expected}`;
    } else {
      const inner = mismatch(found, expected, `${name}.`);
      if (inner) return inner;
    }
  }
  return null;
}

/** Check a decoded response against the shape the caller reads; a miss is a BadResponseError. */
function decode<T>(data: unknown, status: number, expect?: Shape): T {
  const problem = expect ? mismatch(data, expect) : null;
  if (problem) throw new BadResponseError(status, `Unexpected answer from the control API: ${problem}. Is the console reaching a NeoCloud node?`);
  return data as T;
}

const readable = (text: string) => (text.length > 200 ? `${text.slice(0, 200)}…` : text);
/** What an error body says: a string `error`, an `error.message`, or the status text; never an object or a page of HTML. */
function failureText(data: unknown, text: string, response: Response): string {
  const error = isObject(data) ? data.error : undefined;
  if (typeof error === "string" && error) return error;
  if (isObject(error) && typeof error.message === "string" && error.message) return error.message;
  if (typeof data === "string" && data && !data.trimStart().startsWith("<")) return readable(text);
  return response.statusText || `HTTP ${response.status}`;
}

/** Call the node's control API. A 401 opens the token dialog; `expect` names the fields the caller reads. */
export async function api<T = unknown>(path: string, init: Init = {}, expect?: Shape): Promise<T> {
  if (transport) return decode<T>(await transport(path, init), 200, expect);
  const headers: Record<string, string> = {};
  const saved = token.get();
  if (saved) headers.authorization = `Bearer ${saved}`;
  let body: BodyInit | undefined;
  if (init.package) {
    headers["content-type"] = "application/octet-stream";
    body = init.package;
  } else if (init.json !== undefined) {
    headers["content-type"] = "application/json";
    body = JSON.stringify(init.json);
  }
  const response = await fetch(path, { method: init.method ?? "GET", headers, body });
  if (response.status === 401) auth.needed = true;
  const text = await response.text();
  let data: unknown = null;
  let json = true;
  if (text) {
    try { data = JSON.parse(text); } catch { data = text; json = false; }
  }
  if (!response.ok) throw new ApiError(response.status, failureText(data, text, response));
  if (!json) throw new BadResponseError(response.status, "The control API answered with something that is not JSON. Is the console reaching a NeoCloud node?");
  return decode<T>(data, response.status, expect);
}

/** Build a control API path, percent-encoding every interpolated segment: `` apiPath`/api/apps/${app}/secrets/${name}` ``. */
export const apiPath = (strings: TemplateStringsArray, ...values: string[]) =>
  strings.reduce((out, part, i) => out + part + (i < values.length ? encodeURIComponent(values[i]!) : ""), "");

export const errorMessage = (error: unknown) => (error instanceof Error ? error.message : String(error));
