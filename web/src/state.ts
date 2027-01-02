import { batch, createSignal, type Accessor, type Setter } from "solid-js";
import type { Booking, Category, Me } from "./data.ts";
import type { Answer } from "./ki.ts";
import type { Period, Range } from "./periods.ts";
import type { Reading } from "./receipt-parts.ts";
import { Refused, ask, readReply, toCents, type Reply } from "./wire.ts";

export type Sheet =
  | { kind: "free" } | { kind: "add"; monthly?: boolean; account?: string } | { kind: "connect"; way?: string; bank?: string; landed?: Landed } | { kind: "ki-connect"; edit?: boolean } | { kind: "category"; id?: string; assign?: string } | { kind: "sort-in"; id: string; hits: Hit[] } | { kind: "ki-month"; month: string } | { kind: "filter" } | { kind: "bulk" } | { kind: "suggested" } | { kind: "widget" } | { kind: "range" } | { kind: "cards" } | { kind: "news" } | { kind: "goal"; id?: string; feed?: string } | { kind: "rule" | "loan" | "project"; id?: string } | { kind: "import" } | { kind: "tax" } | { kind: "invite" } | { kind: "backups" } | { kind: "unlock"; from: File | string } | { kind: "codes"; had: boolean; renewable?: boolean; renewed?: boolean }
  | { kind: "settle"; from: string; to: string }
  | { kind: "settled" | "coming" | "person" | "booking" | "contract" | "limit" | "position" | "bank" | "account" | "balance" | "cancel" | "notice" | "shared" | "collect" | "offer"; id: string };
/** A bank that has just been allowed, and the number of the newest account from before. */
export interface Landed { bank: string; known: number }
export type HeadId = "weg" | "glas" | "kreis";
export interface Place { category: string; sub?: string }
export interface Hit extends Place { name: string; count: number; from: string | null }
/** What a filter calls bookings that lie right in the category. */
export const WHOLE = "Ohne Unterkategorie";
export interface Filter { category?: string; sub?: string; month?: string; range?: Range; guarantee?: boolean; tax?: boolean }
/** Whoever was invited learns with `offered` whether they could switch it on. */
export interface Ki { on: boolean; offered?: boolean; service: string | null; address: string; model: string; hasKey: boolean; ask: boolean; review: boolean; sort: boolean; notes: boolean; receipts: boolean; finds: boolean; saving: boolean; entry: boolean }
export type CardId = "vermoegen" | "ki" | "grenzen" | "offen" | "kommt" | "ziele" | "kredite" | "jahr" | "monat" | "wofuer" | "zuletzt" | "fristen" | "projekte" | "dividenden" | "kasse";
export const CARDS: CardId[] = ["vermoegen", "ki", "grenzen", "offen", "kommt", "kasse", "ziele", "kredite", "jahr", "monat", "wofuer", "zuletzt", "fristen", "projekte", "dividenden"];
/** Off until somebody wants them. */
export const MORE_CARDS: CardId[] = ["monat", "wofuer", "zuletzt", "fristen", "projekte", "dividenden"];

/** What a person arranged for themselves. It is kept on the server, so every device shows it. */
export interface Prefs {
  /** The cards of the overview in the order the user gave them, and those switched off. */
  cards: CardId[]; hidden: CardId[];
  /** How the accounts are shown, and the order of the settings where it was changed. */
  dense: boolean; settings: string[];
  /** What the assistant pointed out and the user has closed. */
  seen: string[];
  notify: Record<string, boolean>;
  /** The person the letters are from. */
  me: Me;
  widget: { shows: string; hide: boolean; period: Period };
  /** The last words that were looked for, the newest first. */
  searched: string[];
}
type Server = Omit<Reply, "full" | "gone" | "prefs" | "ki"> & Prefs & { ki: Ki };

/** What only this device knows, most of it until the app is closed. */
export interface View {
  /** Nothing to show yet, the password is missing, the server cannot open its data or seals it with a new key, or it cannot be reached. */
  stage: "loading" | "locked" | "moved" | "renewing" | "offline" | "stranger" | "ready";
  sheet: Sheet | null; toast: string | null;
  /** What takes the change back that the toast tells of. */
  undo: string | null; picked: string[]; filter: Filter;
  /** What is typed into the search of the bookings. */
  find: string;
  /** What is typed into the search over everything. */
  seek: string;
  /** Accounts whose bookings are switched off in the list, and whether archived ones can be chosen at all. */
  off: string[]; archive: boolean;
  /** `done` is the booking an answer has entered. */
  chat: { who: "me" | "ki"; q: string; a?: Answer; done?: string }[];
  /** What was read on the receipts of bookings. It stays until the app is closed, so nobody pays for reading the same one twice. */
  readings: Record<string, Reading>;
  /** What the evaluation adds up, shared by its views, and the one month in it that was picked on the line. */
  range: Range | null; focus: string | null;
  /** Which of the three heads of the overview is in view. */
  head: HeadId;
  hide: boolean; lock: boolean;
}

/** One signal for each field behind plain property reads, so a page only follows the fields it reads. */
function fields<T extends object>(start: T) {
  const read = {} as T;
  const write = {} as { [K in keyof T]: Setter<T[K]> };
  for (const key of Object.keys(start) as (keyof T)[]) {
    const [get, set] = createSignal(start[key]) as [Accessor<T[typeof key]>, Setter<T[typeof key]>];
    Object.defineProperty(read, key, { get, enumerable: true });
    write[key] = set;
  }
  const put = (patch: Partial<T>) => batch(() => { for (const key of Object.keys(patch) as (keyof T)[]) if (key in write) write[key](() => patch[key] as T[typeof key]); });
  return [read as Readonly<T>, put] as const;
}

const NO_KI: Ki = { on: false, service: null, address: "", model: "", hasKey: false, ask: true, review: true, sort: true, notes: true, receipts: true, finds: true, saving: true, entry: true };
const NO_PREFS: Prefs = { cards: CARDS, hidden: MORE_CARDS, dense: false, settings: [], seen: [], notify: { low: true, limit: true, price: true, access: true, review: false, pot: false }, me: { name: "", street: "", town: "" }, widget: { shows: "free", hide: false, period: { kind: "month", from: "", to: "" } }, searched: [] };
const NOBODY = { id: "", name: "", owner: true };
const [server, putServer] = fields<Server>({
  rev: 0, today: new Date().toLocaleDateString("sv"), currency: "EUR", person: NOBODY, bookings: [], accounts: [], crossings: [], banks: [], categories: [], contracts: [], candidates: [], rules: [], goals: [], loans: [], projects: [], positions: [], coins: {}, upcoming: [], pot: undefined, worth: [], people: [], offers: [], backups: undefined, consent: undefined, locked: false,
  ...NO_PREFS, ki: NO_KI,
});
/** What somebody has looked for, picked and asked, which is nobody else's business. */
const UNTOUCHED = { sheet: null, toast: null, undo: null, picked: [], filter: {}, find: "", seek: "", off: [], archive: false, chat: [], readings: {}, range: null, focus: null } satisfies Partial<View>;
const device = (key: string) => localStorage.getItem(`cashcalibur-${key}`);
const [view, set] = fields<View>({ stage: "loading", ...UNTOUCHED, head: (device("head") as HeadId | null) ?? "weg", hide: device("hide") === "true", lock: device("lock") === "true" });

/** Everything the pages show. Reading a field in a component keeps that place up to date, so it is never taken apart up front. */
export const state = Object.defineProperties({}, { ...Object.getOwnPropertyDescriptors(server), ...Object.getOwnPropertyDescriptors(view) }) as Readonly<Server & View>;
export { set };
export function setOnDevice(patch: Partial<Pick<View, "head" | "hide" | "lock">>) {
  for (const [key, value] of Object.entries(patch)) localStorage.setItem(`cashcalibur-${key}`, String(value));
  set(patch);
}

const isObject = (x: unknown): x is Record<string, unknown> => typeof x === "object" && x !== null && !Array.isArray(x);
/** Keeps the parts that did not change, so that nothing on the page is drawn again for them. */
function keep<T>(old: T, next: T): T {
  const said = JSON.stringify(next);
  if (JSON.stringify(old) === said) return old;
  if (isObject(old) && isObject(next)) return Object.fromEntries(Object.entries(next).map(([k, v]) => [k, keep(old[k], v)])) as T;
  if (!Array.isArray(old) || !Array.isArray(next)) return next;
  const known = new Map(old.map((x) => [JSON.stringify(x), x]));
  return next.map((x) => known.get(JSON.stringify(x)) ?? x) as T;
}

function merged(reply: Reply): Booking[] {
  if (!reply.full && !reply.bookings.length && !reply.gone.length) return state.bookings;
  const all = new Map(reply.full ? [] : state.bookings.map((b) => [b.id, b]));
  for (const id of reply.gone) all.delete(id);
  for (const b of reply.bookings) all.set(b.id, b);
  return [...all.values()].sort((a, b) => b.day.localeCompare(a.day) || Number(b.id) - Number(a.id));
}

/** Another device may have renamed or deleted the category the bookings are filtered by. */
function filterFor(categories: Category[]): Filter {
  const { filter } = state;
  const was = state.categories.find((c) => c.name === filter.category);
  const now = categories.find((c) => c.id === was?.id);
  if (!was || now === was) return filter;
  const { sub } = filter;
  return { ...filter, category: now?.name, sub: now && (sub === WHOLE || now.subs.some((s) => s.name === sub)) ? sub : undefined };
}

/** Arrangements on their way to the server. They stay on top of what it sends meanwhile, so a quick second click never builds on an older one. */
const ahead = new Set<Partial<Prefs>>();
/** Counts how often the page has started over. What was asked for before that is about data it has let go of. */
let era = 0;
function take(raw: Reply, asked: number): Promise<void> | void {
  if (asked !== era) return;
  // An answer that was overtaken by a newer one knows less than the page does.
  if (!raw.full && raw.rev < state.rev) return;
  if (state.person.id && raw.person.id !== state.person.id) {
    // Somebody else has signed in, perhaps in another tab.
    leave();
    return sync();
  }
  const reply = readReply(raw);
  const { full: _full, gone: _gone, bookings: _bookings, prefs, ki, ...rest } = reply;
  // The other person gets no word about the backups, nobody one about the pot while they are alone, and most of the time no bank waits.
  const next = { backups: undefined, pot: undefined, consent: undefined, ...rest, ...NO_PREFS, ...(prefs as Partial<Prefs>), ...(Object.assign({}, ...ahead) as Partial<Prefs>), ki: { ...NO_KI, ...(ki as Partial<Ki>) } };
  next.cards = [...next.cards.filter((c) => CARDS.includes(c)), ...CARDS.filter((c) => !next.cards.includes(c))];
  const patch = Object.fromEntries(Object.entries(next).map(([k, v]) => [k, keep(state[k as keyof Server], v)]));
  batch(() => { set({ stage: "ready", filter: filterFor(patch.categories as Category[]) }); putServer({ ...patch, bookings: merged(reply) }); });
}

let asking: Promise<void> | null = null;
/** The newest revision that was told of while a request was under way, whose answer may be older. */
let told = 0;
/** When the server last answered. */
let heard = 0;
/** Fetches what changed. Several calls at once share one request. */
export function sync(): Promise<void> {
  // Signed out in another tab, which may not have reached the server.
  if (state.person.id && localStorage.getItem(LEAVING)) leave();
  if (asking) return asking;
  const from = era;
  const mine = catchUp(from).catch((e: Refused) => {
    if (from !== era) return;
    if (e.code === "signed_out") set({ stage: "locked" });
    else if (e.code === "start_locked") set({ stage: "moved" });
    else if (e.code === "renewing") set({ stage: "renewing" });
    else if (e.code === "host_unknown") set({ stage: "stranger" });
    else if (state.stage === "loading") set({ stage: "offline" });
  }).finally(() => { if (asking === mine) asking = null; });
  asking = mine;
  return mine;
}
async function catchUp(from: number) {
  if (localStorage.getItem(LEAVING)) {
    await ask("POST", "signin/v1/logout");
    localStorage.removeItem(LEAVING);
  }
  do {
    told = 0;
    const reply = await ask<Reply>("GET", `state?since=${state.rev}`);
    heard = Date.now();
    await take(reply, from);
  } while (from === era && told > state.rev);
}

/** How long to wait before a server that was out of reach is asked again. */
export const AGAIN = 5000;
/** How long a page that nobody looks at still listens. Browsers open few connections to one server, and hidden tabs would take them all. */
const REST = 10_000;
/** How long a device may take to find its network again before the server counts as out of reach. */
const PATIENCE = 8000;
/** How long to wait where the server still has the old day after midnight. */
const LATER = 10 * 60_000;
const toMidnight = () => new Date().setHours(24, 0, 5, 0) - Date.now();
/** Hears about changes from other devices and catches up when the app comes back to the front. `unheard` is told once if the server does not answer then, and `back` whenever the news come again after a break. */
export function listen(unheard: () => void, back: () => void) {
  let news: EventSource | undefined, late = 0, rest = 0, doubt = 0, night = 0, broken = false;
  const open = () => {
    const source = new EventSource("/api/events");
    news = source;
    source.onmessage = (e) => {
      // Zero stands for changes that were missed.
      const rev = Number(e.data) || Infinity;
      if (rev <= state.rev) return;
      if (asking) told = Math.max(told, rev);
      else void sync();
    };
    source.onopen = () => {
      void sync();
      if (broken) back();
      broken = false;
    };
    source.onerror = () => {
      broken = true;
      // The news end with the session, and only asking tells that apart from a break.
      void sync();
      // Browsers come back after a break by themselves, but not after a proxy has answered for a server that is down.
      if (source.readyState === EventSource.CLOSED) late = setTimeout(open, AGAIN);
    };
  };
  const close = () => { clearTimeout(late); news?.close(); news = undefined; };
  const turned = () => {
    clearTimeout(rest);
    clearTimeout(doubt);
    if (document.hidden) { rest = setTimeout(close, REST); return; }
    if (!news) open();
    const since = Date.now();
    void sync();
    doubt = setTimeout(() => { if (heard < since) unheard(); }, PATIENCE);
  };
  open();
  // The server only tells of changes, and midnight is none.
  const wait = (time: number) => { night = setTimeout(turn, time); };
  const turn = async () => {
    const day = state.today;
    const mine = night;
    await sync();
    if (night === mine) wait(state.today === day ? LATER : toMidnight());
  };
  wait(toMidnight());
  if (document.hidden) turned();
  document.addEventListener("visibilitychange", turned);
  return () => {
    close();
    for (const timer of [rest, doubt, night]) clearTimeout(timer);
    night = 0;
    document.removeEventListener("visibilitychange", turned);
  };
}

/** What takes back the change that was answered last, where the server can. */
export let lastUndo: string | null = null;
/** Sends something that changes data to an endpoint of its own and takes over what comes back. */
export async function send<T = null>(path: string, body: object, method: "POST" | "PUT" | "DELETE" = "POST"): Promise<T> {
  // A window that closes with a change of person still wants to save what was typed there, and that is nothing for the next one.
  if (!state.person.id) throw new Refused("signed_out");
  const from = era;
  try {
    const { result, undo, state: reply } = await ask<{ result: T; undo?: string; state: Reply }>(method, path, body, state.rev);
    void take(reply, from);
    lastUndo = undo ?? null;
    return result;
  } catch (e) {
    if ((e as Refused).code === "signed_out" && from === era) set({ stage: "locked" });
    throw e;
  }
}
const PLAIN = ["prefs", "ki", "backups"];
/** Runs a command. Sums in it are in euros. */
export const act = async <T = null>(command: { do: string } & Record<string, unknown>): Promise<T> => send("do", { command: PLAIN.includes(command.do) ? command : toCents(command) });
export const actAll = <T extends unknown[]>(commands: ({ do: string } & Record<string, unknown>)[]): Promise<T> => act({ do: "all", commands });
/** Shows an arrangement at once and takes it back when the server refuses it. */
export async function arrange(patch: Partial<Prefs>) {
  const before = Object.fromEntries(Object.keys(patch).map((key) => [key, state[key as keyof Prefs]]));
  ahead.add(patch);
  putServer(patch);
  try {
    await act({ do: "prefs", patch });
  } catch (e) {
    if (ahead.has(patch)) putServer(before);
    throw e;
  } finally {
    ahead.delete(patch);
  }
}
/** Lets go of the data and of every answer still under way, so that the next one comes whole. */
export function forget() {
  era++;
  asking = null;
  ahead.clear();
  putServer({ rev: 0, bookings: [] });
}
/** Leaves nothing of a person behind for whoever comes next. */
function leave() {
  forget();
  putServer({ person: NOBODY });
  set({ stage: "loading", ...UNTOUCHED });
}

/** Written down, so that it also holds after the page was closed. */
const LEAVING = "cashcalibur-leaving";
/** Signs this device out. A server out of reach hears of it before anything else is asked. Resolves to whether it knows by the end. */
export async function signOut() {
  localStorage.setItem(LEAVING, "true");
  leave();
  await sync();
  return !localStorage.getItem(LEAVING);
}
/** Starts anew after somebody has signed in. */
export async function enter() {
  localStorage.removeItem(LEAVING);
  forget();
  await sync();
}

/** What hides the figures and who has signed out counts in every tab of the device, so each of them follows a change in another. */
export const followTabs = () => addEventListener("storage", (e) => {
  if (e.key === LEAVING && e.newValue) void sync();
  for (const key of ["hide", "lock"] as const) if (e.key === `cashcalibur-${key}`) set({ [key]: e.newValue === "true" });
});
