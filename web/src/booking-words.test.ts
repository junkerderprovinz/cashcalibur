import { afterEach, expect, test, vi } from "vitest";
import type { Booking } from "./data.ts";
import { answer, booking, shelf } from "./fake-state.ts";

vi.stubGlobal("localStorage", shelf());
vi.stubGlobal("window", globalThis);
const { categoryWord, dayWord, dropAsk, dropSaid, editing, sortedSaid } = await import("./booking-words.ts");
const { today } = await import("./calendar.ts");
const { nextDayOf } = await import("./periods.ts");
const { forget, state, sync } = await import("./state.ts");
const { alikeOf, bookingOf, holds, routeOf, ruleFor, ruleHits, sortBooking, suggested } = await import("./store.ts");
const { standing } = await import("./standing.ts");
afterEach(forget);

let rev = 0;
async function fill(more: Parameters<typeof answer>[0]) {
  vi.stubGlobal("fetch", async () => Response.json(answer({ rev: ++rev, ...more })));
  await sync();
}
const ids = (list: Booking[]) => list.map((b) => b.id).sort();
const accounts = [{ id: "1", name: "Girokonto", bank: null, balance: 0 }, { id: "2", name: "Tagesgeld", bank: null, balance: 0 }];

test("deleting a part says that the whole booking goes", async () => {
  await fill({ bookings: [{ ...booking("1", "Werkstatt Peters"), split: { id: "1", sum: -4600 } }, booking("2", "Kiosk")] });
  const [part, whole] = [bookingOf("1")!, bookingOf("2")!];
  expect([dropAsk(part), dropSaid(part)]).toEqual(["Alle Teile löschen?", "Werkstatt Peters ist mit allen Teilen gelöscht, zusammen 46,00\u00a0€."]);
  expect([dropAsk(whole), dropSaid(whole)]).toEqual(["Wirklich löschen?", "Kiosk ist gelöscht."]);
});

test("sorting several bookings only counts those that moved", () => {
  const place = { category: "Freizeit", sub: "Kino" };
  expect(sortedSaid(1, 1, place)).toBe("1 Buchung zählt jetzt zu Kino.");
  expect(sortedSaid(3, 4, place)).toBe("3 Buchungen zählen jetzt zu Kino. Eine Erstattung bleibt bei ihrem Einkauf.");
  expect(sortedSaid(1, 3, place)).toBe("1 Buchung zählt jetzt zu Kino. 2 Erstattungen bleiben bei ihrem Einkauf.");
});

test("only spending still has to say what it was for", () => {
  expect(categoryWord(null, true)).toBeUndefined();
  expect(categoryWord({ category: "Freizeit" }, true)).toBe("Freizeit");
  expect(categoryWord({ category: "Freizeit", sub: "Kino" }, true)).toBe("Kino");
  expect(categoryWord(null, false)).toBe("Einkommen");
});

test("a day close by goes by its word, any other by its date", () => {
  expect([today(), nextDayOf(today())].map(dayWord)).toEqual(["Heute", "Morgen"]);
  expect(dayWord("2020-03-09")).toBe("9. März 2020");
});

test("editing a booking sorts it only where its category has changed", () => {
  const own = { ...booking("1", "Kiosk"), category: "Freizeit" };
  const typed = { name: "Kiosk am See", amount: 4, day: "2026-11-03", account: "1" };
  const edit = { do: "editBooking", id: "1", ...typed };
  expect(editing(own, typed, { category: "Freizeit" })).toEqual([edit]);
  expect(editing(own, typed, null)).toEqual([edit]);
  expect(editing(own, typed, { category: "Freizeit", sub: "Kino" })).toEqual([edit, { do: "sort", id: "1", place: { category: "Freizeit", sub: "Kino" }, always: false }]);
});

test("a short word of a rule has to stand alone in a name", () => {
  expect(["OBI Markt 12", "obi", "Obi-Markt", "Mobi Obi"].filter((name) => holds(name, "Obi"))).toHaveLength(4);
  expect(["mobilcom", "Tobias Brandt", "Obiobi"].filter((name) => holds(name, "Obi"))).toEqual([]);
  expect(holds("Stadtbäckerei Korn", "Bäckerei")).toBe(true);
});

test("the longest word decides which rule a booking belongs to", async () => {
  await fill({
    bookings: [booking("1", "Werkstatt Peters"), booking("2", "Peters Blumen"), { ...booking("3", "Peters Blumen"), refundOf: "2" }],
    rules: [{ id: "1", name: "Werkstatt Peters", category: "Auto", by: "du" }, { id: "2", name: "Peters", category: "Garten", by: "du" }],
  });
  expect(ruleFor("Werkstatt Peters")?.category).toBe("Auto");
  expect(ids(ruleHits(["Peters"], "2"))).toEqual(["2"]);
  expect(ids(ruleHits(["Werkstatt Peters KG", "Werkstatt"], "1"))).toEqual(["1"]);
});

test("of two words as long the first by the alphabet decides", async () => {
  await fill({
    bookings: [booking("1", "Praxis Müller")],
    rules: [{ id: "1", name: "Praxis", category: "Gesundheit", by: "du" }, { id: "2", name: "Müller", category: "Garten", by: "du" }],
  });
  expect(ruleFor("Praxis Müller")?.category).toBe("Garten");
  expect(ruleHits(["Praxis"], "1")).toEqual([]);
  expect(ids(ruleHits(["Müller"], "2"))).toEqual(["1"]);
});

test("transfers and refunds of other shops do not move along with a booking", async () => {
  const transfer = { ...booking("3", "Mara Muster"), route: ["1", "2"] };
  await fill({ accounts, bookings: [
    booking("1", "Mara Muster"), booking("2", "Mara Muster"), transfer, { ...transfer, id: "4", amount: 1200, account: "2" }, booking("5", "Kiosk"),
    { ...booking("6", "Mara Muster"), amount: 500, refundOf: "5" }, { ...booking("7", "Mara Muster"), amount: 500, refundOf: "2" },
  ] });
  expect(ids(alikeOf(bookingOf("1")!))).toEqual(["1", "2", "7"]);
  expect(ids(alikeOf(bookingOf("3")!))).toEqual(["3"]);
});

test("sorting a transfer does not claim to have moved earlier ones", async () => {
  const transfer = { ...booking("1", "Mara Muster"), route: ["1", "2"] };
  await fill({ accounts, bookings: [transfer, { ...transfer, id: "2" }, booking("3", "Kiosk"), booking("4", "Kiosk")] });
  vi.stubGlobal("fetch", async () => Response.json({ result: null, state: answer({ rev, accounts, full: false }) }));
  await sortBooking("1", { category: "Urlaub" }, true);
  expect(state.toast).toBe("Mara Muster zählt jetzt zu Urlaub.");
  await sortBooking("3", { category: "Urlaub" }, true);
  expect(state.toast).toBe("Kiosk zählt jetzt zu Urlaub, auch früher.");
});

test("the way of a transfer tells a hidden account from a deleted one", async () => {
  await fill({ accounts, bookings: [{ ...booking("1", "Umbuchung"), route: ["1", null] }, { ...booking("2", "Umbuchung"), route: ["1", "9"] }] });
  expect(["1", "2"].map((id) => routeOf(bookingOf(id)!))).toEqual(["Girokonto > Anderes Konto", "Girokonto > Gelöschtes Konto"]);
});

test("money that goes to a hidden account every month feeds no goal", async () => {
  const months = ["2026-11", "2026-10", "2026-09"];
  const every = (from: number, name: string, to: string | null) => months.map((m, i) => ({ ...booking(String(from + i), name), day: `${m}-03`, route: ["1", to] }));
  await fill({ accounts, bookings: [...every(1, "Sparen", "2"), ...every(4, "Haushalt", null)] });
  expect(standing().map((s) => [s.name, s.lands])).toEqual([["Sparen", "2"]]);
});

test("suggestions are gathered by name and category, the most common first", async () => {
  const cinema = { category: "Freizeit", sub: "Kino" };
  const loose = (id: string, name: string, idea?: { category: string; sub?: string }) => ({ ...booking(id, name), category: null, idea });
  const bookings = [
    loose("1", "Lindenhof", { category: "Wohnen" }), loose("2", "Basar", cinema), loose("3", "Basar", cinema), loose("4", "Basar", { category: "Freizeit" }),
    loose("5", "Kiosk"), { ...booking("6", "Basar"), category: "Wohnen", idea: cinema },
  ];
  await fill({ bookings, ki: { on: true, sort: true } });
  expect(suggested().map((s) => [s.name, s.place, s.ids.toSorted()])).toEqual([["Basar", cinema, ["2", "3"]], ["Basar", { category: "Freizeit", sub: undefined }, ["4"]], ["Lindenhof", { category: "Wohnen", sub: undefined }, ["1"]]]);
  await fill({ bookings, ki: { on: true, sort: false } });
  expect(suggested()).toEqual([]);
});
