import { expect, test, vi } from "vitest";
import { answer, booking } from "./fake-state.ts";

vi.stubGlobal("localStorage", { getItem: () => null, setItem: () => {} });
const { state, sync } = await import("./state.ts");
const { finished, history } = await import("./calendar.ts");

async function fill(...days: string[]) {
  vi.stubGlobal("fetch", async () => Response.json(answer({ rev: state.rev + 1, bookings: days.map((day, i) => ({ ...booking(String(i + 1), "Markt"), day })) })));
  await sync();
}

test("a booking from long before anybody was born does not begin the record", async () => {
  for (const odd of ["0001-01-01", "-000001-01-01"]) {
    await fill(odd, "2026-10-02");
    expect(history()).toEqual(["2026-10", "2026-11", "2026-12"]);
    expect(finished()).toEqual(["2026-10", "2026-11"]);
    await fill(odd);
    expect(history()).toEqual(["2026-12"]);
  }
});

test("the running month is there when the only booking is dated ahead", async () => {
  await fill("2027-01-02");
  expect(history()).toEqual(["2026-12"]);
});
