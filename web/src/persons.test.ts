import { beforeEach, expect, test, vi } from "vitest";
import type { Account, Person } from "./data.ts";
import { heldBy, ownFigure, portraitOf, seers } from "./persons.ts";

const { shared } = vi.hoisted(() => ({ shared: { today: "2026-12-24", bookings: [], person: { id: "1" }, people: [] as Person[] } }));
vi.mock("./state.ts", () => ({ state: shared }));

const person = (id: string, name: string): Person => ({ id, name, owner: id === "1", joined: true });
const account = (more: Partial<Account>) => ({ id: "7", holder: "1", name: "Giro", ...more }) as Account;
beforeEach(() => { shared.people = [person("1", "Lina"), person("2", "Mara"), person("3", "Kim")]; });

test("an account says who else sees it", () => {
  expect(seers([])).toBe("Nur ich");
  expect(seers(["3"])).toBe("Kim");
  expect(seers(["2", "3"])).toBe("Mara und Kim");
});
test("only what somebody else holds carries a name", () => {
  expect(heldBy(account({}))).toBeUndefined();
  expect(heldBy(account({ holder: "2" }))).toBe("Von Mara");
  shared.people = [person("1", ""), person("2", "Mara")];
  shared.person = { id: "2" };
  expect(heldBy(account({ holder: "1" }))).toBe("Für dich freigegeben");
});
test("a picture comes from the server, from the page or is missing", () => {
  const mara = person("2", "Mara");
  expect(portraitOf(mara)).toBeUndefined();
  expect(portraitOf({ ...mara, photo: "a1" })).toBe("/api/people/2/photo?v=a1");
  expect(portraitOf({ ...mara, photo: "data:image/jpeg;base64,AA" })).toBe("data:image/jpeg;base64,AA");
});
test("only somebody who built a figure for themselves has one to cheer", () => {
  const built = { figure: { hair: "short" }, photo: "a1" };
  shared.person = { id: "1" };
  shared.people = [person("1", "Lina"), { ...person("2", "Mara"), ...built }];
  expect(ownFigure()).toBeUndefined();
  shared.people = [{ ...person("1", "Lina"), photo: "a1" }];
  expect(ownFigure()).toBeUndefined();
  shared.people = [{ ...person("1", "Lina"), ...built }];
  expect(ownFigure()).toMatchObject(built);
});
