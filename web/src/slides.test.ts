import { expect, test, vi } from "vitest";
import type { Booking } from "./data.ts";
import { answer, booking } from "./fake-state.ts";

vi.stubGlobal("localStorage", { getItem: (key: string) => (key.endsWith("language") ? "en" : null), setItem: () => {} });
const { sync } = await import("./state.ts");
const { monthSlides, monthToShow, yearSlides, yearToShow } = await import("./slides.ts");

const category = (name: string, hue: number, more = {}) => ({ name, art: null, hue, subs: [], limit: null, words: "", ...more });
const contract = (name: string, amount: number, next: string, more = {}) => ({ id: name, name, amount, day: Number(next.slice(8)), next, account: "1", category: null, from: "2026-01", notice: "", remind: false, ...more });
let made = 0;
const booked = (day: string, name: string, amount: number, category: string | null = null, more: Partial<Booking> = {}) => ({ ...booking(`${++made}`, name), day, amount, category, ...more });
async function fill({ bookings = [], ...more }: { bookings?: Booking[]; [key: string]: unknown }) {
  const accounts = [{ id: "1", name: "Girokonto", bank: null, balance: 100000, kind: "giro" }];
  const categories = [category("Lebensmittel", 1), category("Freizeit", 2), category("Auto", 3), category("Haus", 4), category("Einkommen", 5, { kind: "in" })];
  const list = bookings.toSorted((a, b) => b.day.localeCompare(a.day));
  vi.stubGlobal("fetch", async () => Response.json(answer({ accounts, categories, bookings: list, ...more })));
  await sync();
}
const slide = (month: string, id: string) => monthSlides(month).find((s) => s.id === id);

/** The same shopping three months in a row, so the next one has something to be compared with. */
const ordinary = ["2026-08", "2026-09", "2026-10"].flatMap((m) => [booked(`${m}-01`, "Bäckerei", -10000, "Lebensmittel"), booked(`${m}-20`, "Kino", -5000, "Freizeit")]);

test("a month says what went out, what came in and how that compares", async () => {
  await fill({ bookings: [...ordinary, booked("2026-11-02", "Markt", -30000, "Lebensmittel"), booked("2026-11-03", "Gehalt", 200000, "Einkommen")] });
  expect(slide("2026-11", "auf")).toMatchObject({ over: "Your month", big: "November", art: "p-laterne" });
  expect(slide("2026-11", "aus")).toMatchObject({ big: "€300", text: "That's €150 more than usual. You took in €2,000." });
});

test("the running month is compared with the same day of the others", async () => {
  await fill({ today: "2026-11-10", bookings: [...ordinary, booked("2026-11-02", "Markt", -4000, "Lebensmittel")] });
  expect(slide("2026-11", "aus")).toMatchObject({ big: "€40", text: "That's €60 less than you usually spend by this day. You took in €0." });
});

test("the assistant can explain a month where it is allowed to", async () => {
  const bookings = [booked("2026-11-02", "Markt", -4000)];
  await fill({ bookings });
  expect(slide("2026-11", "aus")!.explains).toBeUndefined();
  await fill({ bookings, ki: { on: true, review: true } });
  expect(slide("2026-11", "aus")!.explains).toBe("2026-11");
});

test("a booking dated ahead is not spent yet", async () => {
  await fill({ today: "2026-12-10", bookings: [booked("2026-12-02", "Markt", -4000), booked("2026-12-28", "Werkstatt", -90000)] });
  expect(slide("2026-12", "aus")).toMatchObject({ big: "€40" });
});

test("the biggest category comes with the next three as bars", async () => {
  await fill({ bookings: [booked("2026-11-02", "a", -40000, "Auto"), booked("2026-11-02", "b", -30000, "Haus"), booked("2026-11-02", "c", -20000, "Freizeit"), booked("2026-11-02", "d", -10000, "Lebensmittel")] });
  expect(slide("2026-11", "wofuer")).toMatchObject({ tint: 3, bars: [{ sum: 300, share: 0.75, tint: 4 }, { sum: 200, share: 0.5 }, { sum: 100, share: 0.25 }] });
});

test("what stands out is not the biggest category again", async () => {
  await fill({ bookings: [...ordinary, booked("2026-11-02", "Markt", -30000, "Lebensmittel"), booked("2026-11-09", "Konzert", -15000, "Freizeit")] });
  expect(slide("2026-11", "anders")).toMatchObject({ over: "More than usual went on", tint: 2, text: "€150 this time, €100 more than usual." });
});

test("the most expensive day names its biggest purchase and leaves contracts out", async () => {
  await fill({
    contracts: [contract("Miete", 90000, "2026-12-01")],
    bookings: [booked("2026-11-01", "Lindenhof", -90000, "Haus", { contract: "Miete" }), booked("2026-11-14", "Möbelhaus", -25000, "Haus"), booked("2026-11-14", "Markt", -5000, "Lebensmittel"), booked("2026-11-20", "Kino", -2000, "Freizeit")],
  });
  expect(slide("2026-11", "tag")).toMatchObject({ big: "14 November", text: "€300 went out that day, €250 of it at Möbelhaus." });
});

test("a day with a single purchase says where it was", async () => {
  await fill({ bookings: [booked("2026-11-14", "Möbelhaus", -25000, "Haus"), booked("2026-11-20", "Kino", -2000, "Freizeit")] });
  expect(slide("2026-11", "tag")).toMatchObject({ text: "€250 went out that day, all of it at Möbelhaus." });
});

test("a month looks ahead to the contracts of the next one", async () => {
  await fill({
    contracts: [
      contract("Miete", 90000, "2027-01-02"), contract("Strom", 8000, "2027-01-15"), contract("Handy", 2000, "2027-01-20"), contract("Musik", 1000, "2027-01-09"),
      contract("Versicherung", 40000, "2027-03-01", { every: 12 }), contract("Verein", 6000, "2027-01-05", { every: 3 }), contract("Fitness", 3000, "2026-12-28", { until: "2026-12" }),
    ],
    bookings: [booked("2026-12-02", "Markt", -4000)],
  });
  expect(slide("2026-12", "kommt")).toMatchObject({ over: "Contracts in January 2027", big: "€1,070", text: "5 contracts are due. These three cost the most.", bars: [{ name: "Miete", sum: 900, share: 1 }, { name: "Strom", sum: 80 }, { name: "Verein", sum: 60 }] });
});

test("a contract that has already gone off this month still belongs to it", async () => {
  await fill({ today: "2026-12-05", contracts: [contract("Miete", 90000, "2027-01-02")], bookings: [booked("2026-11-02", "Markt", -4000)] });
  expect(slide("2026-11", "kommt")).toMatchObject({ big: "€900" });
});

test("a month from long ago looks ahead to nothing that is over", async () => {
  await fill({ contracts: [contract("Miete", 90000, "2027-01-02")], bookings: [...ordinary, booked("2026-12-02", "Markt", -4000)] });
  expect(slide("2026-09", "kommt")).toBeUndefined();
});

test("an empty month has nothing but its cover, its sum and what was saved", async () => {
  await fill({ bookings: [booked("2026-10-02", "Markt", -4000), booked("2026-12-02", "Markt", -4000)] });
  expect(monthSlides("2026-11").map((s) => s.id)).toEqual(["auf", "aus", "sparen"]);
});

test("the first week of a month looks back at the one before", async () => {
  const before = [booked("2026-11-02", "Markt", -4000)];
  await fill({ today: "2026-12-07", bookings: before });
  expect(monthToShow()).toBe("2026-11");
  await fill({ today: "2026-12-08", bookings: before });
  expect(monthToShow()).toBe("2026-12");
});

test("the very first month has none before it", async () => {
  await fill({ today: "2026-12-03", bookings: [booked("2026-12-01", "Markt", -4000)] });
  expect(monthToShow()).toBe("2026-12");
});

test("the year ends with a look at the next one", async () => {
  await fill({ bookings: [booked("2026-11-02", "a", -40000, "Auto"), booked("2026-12-02", "b", -30000, "Haus")] });
  const list = yearSlides("2026");
  expect(list[0]).toMatchObject({ id: "auf", big: "2026" });
  expect(list.at(-1)).toMatchObject({ id: "neu", big: "2027" });
});

test("January looks back at the year before", async () => {
  const before = [booked("2026-11-02", "Markt", -4000)];
  await fill({ today: "2027-01-31", bookings: before });
  expect(yearToShow()).toBe("2026");
  await fill({ today: "2027-02-01", bookings: before });
  expect(yearToShow()).toBe("2027");
});

test("the very first year has none before it", async () => {
  await fill({ today: "2027-01-10", bookings: [booked("2027-01-05", "Markt", -4000)] });
  expect(yearToShow()).toBe("2027");
});

test("a year that is over ends with its December", async () => {
  await fill({
    today: "2027-01-10",
    worth: [{ month: "2025-12", value: 50000 }, { month: "2026-12", value: 80000 }, { month: "2027-01", value: 100000 }],
    bookings: [booked("2026-01-02", "Markt", -24000, "Lebensmittel"), booked("2026-12-02", "Gehalt", 120000, "Einkommen"), booked("2027-01-05", "Werkstatt", -90000, "Auto")],
  });
  const of = (id: string) => yearSlides("2026").find((s) => s.id === id);
  expect(of("aus")).toMatchObject({ big: "€240", text: "You took in €1,200. On average, €20 went out each month." });
  expect(of("sparen")).toMatchObject({ text: "Your net worth grew by €300." });
  expect(of("neu")).toMatchObject({ big: "2027" });
});
