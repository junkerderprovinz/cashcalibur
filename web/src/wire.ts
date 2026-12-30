import type { Account, Bank, Booking, Category, Coin, Contract, Crossing, Expected, Goal, Loan, Offer, Person, Position, Pot, Project, Rule } from "./data.ts";
import { language } from "./i18n.ts";

/** What the server knows. Bookings come as changes, everything else comes whole. */
export interface Reply {
  rev: number; full: boolean; today: string; currency: string; person: { id: string; name: string; owner: boolean };
  bookings: Booking[]; gone: string[]; accounts: Account[]; crossings: Crossing[]; banks: Bank[]; categories: Category[]; contracts: Contract[]; candidates: Contract[];
  rules: Rule[]; goals: Goal[]; loans: Loan[]; projects: Project[]; positions: Position[]; coins: Record<string, Coin>;
  upcoming: Expected[]; worth: { month: string; value: number }[]; people: Person[]; offers: Offer[]; pot?: Pot;
  /** The bank whose consent waits to be confirmed, empty where its name is not known. */
  consent?: string;
  prefs: Record<string, unknown>; ki: Record<string, unknown>; backups?: Record<string, unknown>; locked: boolean;
}

/** Sums travel as cents. Prices of shares and coins do not, they have more digits than that. */
const SUMS = new Set(["amount", "balance", "limit", "target", "saved", "monthly", "sum", "pay", "budget", "value", "opening", "raw", "mine", "others", "meant"]);
const WITH_SUMS = ["bookings", "accounts", "categories", "contracts", "candidates", "goals", "loans", "projects", "upcoming", "worth", "pot"] as const;

function sums<T>(value: T, turn: (n: number) => number): T {
  if (Array.isArray(value)) return value.map((v) => sums(v, turn)) as T;
  if (typeof value !== "object" || value === null) return value;
  return Object.fromEntries(Object.entries(value).map(([k, v]) => [k, typeof v === "number" ? (SUMS.has(k) ? turn(v) : v) : sums(v, turn)])) as T;
}
export const fromCents = <T>(value: T) => sums(value, (n) => n / 100);
export const toCents = <T>(value: T) => sums(value, (n) => {
  const cents = Math.round(n * 100);
  if (Math.abs(cents) > Number.MAX_SAFE_INTEGER) throw new Refused("amount_too_large");
  return cents;
});

export function readReply(raw: Reply): Reply {
  const reply = { ...raw };
  for (const key of WITH_SUMS) Object.assign(reply, { [key]: fromCents(raw[key]) });
  // A pair such as ["BTC", 0.5] is no sum, and neither is what is expected a booking with a number of its own.
  reply.upcoming = reply.upcoming.map((u) => ({ ...u, id: `${u.day} ${u.name}`, account: u.account ?? "" }));
  return reply;
}

/** What the server refused, or `offline` when it was not there at all. */
export class Refused extends Error {
  readonly code: string;
  /** The password is enough to go on with a sign-in that is too old. */
  readonly askPassword: boolean;
  /** The seconds to wait after too many tries. */
  readonly retryAfter: number;
  constructor(code: string, askPassword = false, retryAfter = 0) {
    super(code);
    this.code = code;
    this.askPassword = askPassword;
    this.retryAfter = retryAfter;
  }
}

const ENDED = ["signed_out", "signInFirst"];
const RENEWED = 250;
/** Changes to the sign-in that are under way. The server ends the old session before the answer brings the cookie of the new one. */
const renewals = new Set<Promise<Response>>();
/** Fetches, and asks once more where the session is said to be over. This page may just be renewing it, or another tab, whose answer is still under way. */
export async function reach(input: RequestInfo | URL, given?: RequestInit): Promise<Response> {
  const headers = new Headers(given?.headers);
  headers.set("accept-language", language);
  const init = { ...given, headers };
  const asked = fetch(input, init);
  if (init.method && init.method !== "GET" && String(input).includes("/signin/")) renewals.add(asked);
  const answer = await asked.finally(() => renewals.delete(asked));
  if (answer.status !== 401 || !ENDED.includes((await answer.clone().json().catch(() => ({}))).error)) return answer;
  await Promise.allSettled([new Promise((go) => setTimeout(go, RENEWED)), ...renewals]);
  return fetch(input, init);
}

const RETRY = 10 * 60_000;
/** The newest press, while nobody knows whether it went through. The same one again is another try and keeps its id, so the server counts it once. */
let pressed: { what: string; id: string; at: number } | undefined;
const newId = () => Array.from(crypto.getRandomValues(new Uint8Array(16)), (n) => n.toString(16).padStart(2, "0")).join("");
/** What tells one body from another. Files are known by their name, size and age. */
const contentOf = (body: unknown) => JSON.stringify(body instanceof FormData ? [...body] : body, (_, v) => (v instanceof Blob ? [(v as File).name, v.size, (v as File).lastModified] : v));
function press(what: string) {
  const id = pressed?.what === what && Date.now() - pressed.at < RETRY ? pressed.id : newId();
  pressed = { what, id, at: Date.now() };
  return pressed;
}

/** Talks to the server. `body` goes out as JSON unless it is a file or a form already, `since` is the revision the page knows. */
export async function ask<T>(method: "GET" | "POST" | "PUT" | "DELETE", path: string, body?: unknown, since?: number): Promise<T> {
  const file = body instanceof Blob || body instanceof FormData;
  const mine = method === "GET" ? undefined : press(`${method} ${path} ${contentOf(body)}`);
  const to = file && since !== undefined ? `${path}${path.includes("?") ? "&" : "?"}since=${since}` : path;
  const sent = file ? body : JSON.stringify(since === undefined ? body : { since, ...(body as object) });
  const headers = { ...(mine && { "idempotency-key": mine.id }), ...(sent !== undefined && !file && { "content-type": "application/json" }) };
  const answer = await reach(`/api/${to}`, { method, headers, body: sent }).catch(() => { throw new Refused("offline"); });
  await check(answer);
  const kind = answer.headers.get("content-type") ?? "";
  // An answer that took long has begun before the server knew how it would end.
  const said = kind.includes("json") ? await answer.json().catch(() => { throw new Refused("offline"); }) : await answer.text();
  if (typeof said?.error === "string") throw new Refused(said.error);
  if (pressed === mine) pressed = undefined;
  return said;
}

/** Why an answer is none, if it is none. The server never sends a page here, so that is the sign-in of a proxy in front of it. */
async function check(answer: Response) {
  if (!answer.ok) {
    const { error, askPassword, retryAfter }: { error?: string; askPassword?: boolean; retryAfter?: number } = await answer.json().catch(() => ({}));
    throw new Refused(error ?? (answer.status >= 502 ? "offline" : "internal"), askPassword, retryAfter);
  }
  if (answer.headers.get("content-type")?.includes("html")) throw new Refused("offline");
}

/** Fetches a file whole, under the name the server gives it. One that is made first takes a POST, which other websites cannot send. */
export async function load(path: string, method: "GET" | "POST" = "GET"): Promise<{ name: string; file: Blob }> {
  const lost = () => { throw new Refused("offline"); };
  const answer = await reach(`/api/${path}`, { method }).catch(lost);
  await check(answer);
  const name = answer.headers.get("content-disposition")?.match(/filename="(.+)"/)?.[1] ?? path;
  return { name, file: await answer.blob().catch(lost) };
}
