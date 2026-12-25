import { createRoot } from "solid-js";
import { beforeEach, expect, test, vi } from "vitest";
import { useSignIn, type Question } from "./sign-in.ts";
import { send } from "./state.ts";
import { Refused, ask } from "./wire.ts";

vi.mock("./state.ts", () => ({ send: vi.fn() }));
vi.mock("./wire.ts", async (real) => ({ ...(await real<typeof import("./wire.ts")>()), ask: vi.fn(() => Promise.resolve()) }));

const done = vi.fn();
const failed = vi.fn();
const signIn = () => createRoot(() => useSignIn(done, failed));
beforeEach(() => { vi.clearAllMocks(); });

test("a sign-in that is left before its first answer ends once it is known", async () => {
  const first = Promise.withResolvers<Question>();
  vi.mocked(send).mockReturnValue(first.promise);
  const bank = signIn();
  const over = bank.start({});
  bank.stop();
  first.resolve({ id: "a", nr: 1, step: "working" });
  await over;
  expect(vi.mocked(ask).mock.calls).toEqual([["DELETE", "fints/a"]]);
  expect(send).toHaveBeenCalledTimes(1);
  expect(bank.question()).toBeUndefined();
  expect(done).not.toHaveBeenCalled();
  expect(failed).not.toHaveBeenCalled();
});
test("what goes wrong after leaving is not told", async () => {
  const first = Promise.withResolvers<Question>();
  vi.mocked(send).mockReturnValue(first.promise);
  const bank = signIn();
  const over = bank.start({});
  bank.stop();
  first.reject(new Refused("service_busy"));
  await over;
  expect(failed).not.toHaveBeenCalled();
  expect(ask).not.toHaveBeenCalled();
});
test("a sign-in is followed to its end", async () => {
  vi.mocked(send).mockResolvedValueOnce({ id: "a", nr: 1, step: "working" }).mockResolvedValueOnce({ id: "a", nr: 2, step: "done", name: "Hausbank" });
  await signIn().start({});
  expect(done).toHaveBeenCalledWith("Hausbank");
});
test("leaving while an answer is under way ends it once", async () => {
  vi.mocked(send).mockResolvedValueOnce({ id: "a", nr: 1, step: "tan", text: "", wrong: false });
  const bank = signIn();
  await bank.start({});
  const second = Promise.withResolvers<Question>();
  vi.mocked(send).mockReturnValue(second.promise);
  const over = bank.answer("123456");
  bank.stop();
  second.resolve({ id: "a", nr: 2, step: "done", name: "Hausbank" });
  await over;
  expect(ask).toHaveBeenCalledTimes(1);
  expect(done).not.toHaveBeenCalled();
});
