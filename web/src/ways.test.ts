import { expect, test } from "vitest";
import { ROUTES } from "./ways.ts";

test("each route says where its banks are once it is picked", () => {
  const places: Record<string, RegExp> = { simplefin: /USA.*Kanada/, lunchflow: /Amerika.*Großbritannien.*Asien/, snaptrade: /Depot/, akahu: /Neuseeland/, pluggy: /Brasilien/, up: /Australien/, monobank: /Ukraine/ };
  for (const route of ROUTES) expect(route.said).toMatch(places[route.id]);
});
