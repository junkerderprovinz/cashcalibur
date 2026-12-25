import type { Account, Bank, Booking, Category, Coin, Contract, Expected, Goal, Loan, Partner, Position, Project, Rule } from "./data.ts";

/** What the server knows. Bookings come as changes, everything else comes whole. */
export interface Reply {
  rev: number; full: boolean; today: string; currency: string; person: { name: string; owner: boolean };
  bookings: Booking[]; gone: string[]; accounts: Account[]; banks: Bank[]; categories: Category[]; contracts: Contract[]; candidates: Contract[];
  rules: Rule[]; goals: Goal[]; loans: Loan[]; projects: Project[]; positions: Position[]; coins: Record<string, Coin>;
  upcoming: Expected[]; worth: { month: string; value: number }[]; partner: Partner | null;
  prefs: Record<string, unknown>; ki: Record<string, unknown>; backups?: Record<string, unknown>; locked: boolean;
}

/** Sums travel as cents. Prices of shares and coins do not, they have more digits than that. */
const SUMS = new Set(["amount", "balance", "limit", "target", "saved", "monthly", "sum", "pay", "budget", "value", "opening"]);
const WITH_SUMS = ["bookings", "accounts", "categories", "contracts", "candidates", "goals", "loans", "projects", "upcoming", "worth"] as const;

function sums<T>(value: T, turn: (n: number) => number): T {
  if (Array.isArray(value)) return value.map((v) => sums(v, turn)) as T;
  if (typeof value !== "object" || value === null) return value;
  return Object.fromEntries(Object.entries(value).map(([k, v]) => [k, typeof v === "number" ? (SUMS.has(k) ? turn(v) : v) : sums(v, turn)])) as T;
}
export const fromCents = <T>(value: T) => sums(value, (n) => n / 100);
export const toCents = <T>(value: T) => sums(value, (n) => Math.round(n * 100));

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
  constructor(code: string, askPassword = false) {
    super(code);
    this.code = code;
    this.askPassword = askPassword;
  }
}

const ENDED = ["signed_out", "signInFirst"];
const RENEWED = 250;
/** Fetches, and asks once more where the session is said to be over. Another request may just have renewed it, and its answer is still under way. */
export async function reach(input: RequestInfo | URL, init?: RequestInit): Promise<Response> {
  const answer = await fetch(input, init);
  if (answer.status !== 401 || !ENDED.includes((await answer.clone().json().catch(() => ({}))).error)) return answer;
  await new Promise((go) => setTimeout(go, RENEWED));
  return fetch(input, init);
}

/** Talks to the server. `body` goes out as JSON unless it is a file or a form already. */
export async function ask<T>(method: "GET" | "POST" | "PUT" | "DELETE", path: string, body?: unknown): Promise<T> {
  const file = body instanceof Blob || body instanceof FormData;
  const sent = body === undefined ? {} : { body: file ? body : JSON.stringify(body), headers: file ? undefined : { "content-type": "application/json" } };
  const answer = await reach(`/api/${path}`, { method, ...sent }).catch(() => { throw new Refused("offline"); });
  if (answer.ok) {
    if (!answer.headers.get("content-type")?.includes("json")) return answer.text() as Promise<T>;
    // An answer that took long has begun before the server knew how it would end.
    const said = await answer.json().catch(() => { throw new Refused("offline"); });
    if (typeof said?.error === "string") throw new Refused(said.error);
    return said;
  }
  throw await refusal(answer);
}
async function refusal(answer: Response) {
  const { error, askPassword }: { error?: string; askPassword?: boolean } = await answer.json().catch(() => ({}));
  return new Refused(error ?? (answer.status >= 502 ? "offline" : "internal"), askPassword);
}

/** Fetches a file whole, under the name the server gives it. */
export async function load(path: string): Promise<{ name: string; file: Blob }> {
  const lost = () => { throw new Refused("offline"); };
  const answer = await reach(`/api/${path}`).catch(lost);
  if (!answer.ok) throw await refusal(answer);
  const name = answer.headers.get("content-disposition")?.match(/filename="(.+)"/)?.[1] ?? path;
  return { name, file: await answer.blob().catch(lost) };
}
