import { thisMonth } from "./calendar.ts";
import type { Account, Contract } from "./data.ts";
import { joined } from "./format.ts";
import { named, plural, t } from "./i18n.ts";
import { nameOf, others } from "./persons.ts";
import { state } from "./state.ts";

/** The contracts that only this account was debited for and that go on without it. Those of loans always do. */
export function onlyHere(a: Account) {
  const [here, elsewhere] = [true, false].map((mine) => new Set(state.bookings.filter((b) => (b.account === a.id) === mine).map((b) => b.contract)));
  const list = state.contracts.filter((c) => here.has(c.name) && !elsewhere.has(c.name) && !(c.until && c.until < thisMonth()));
  const ofLoan = (c: Contract) => state.loans.some((l) => l.name === c.name);
  return { free: list.filter((c) => !ofLoan(c)).length, loans: list.filter(ofLoan).length };
}

/** Says what is deleted with an account and what stays behind without it. `along` takes the contracts with it. */
export function whatGoes(a: Account, cut: string | null, along = false) {
  const mine = state.bookings.filter((b) => b.account === a.id);
  const goals = state.goals.filter((g) => g.account === a.id && !g.joint).length;
  const { free, loans } = onlyHere(a);
  const gone = along ? free : 0;
  const left = along ? 0 : free + loans;
  const seeing = others().filter((p) => a.shared?.includes(p.id)).map(nameOf);
  return [
    mine.length ? plural(mine.length, "The transaction on this account goes too, also from Insights.", "The {n} transactions on this account go too, also from Insights.") : t("There are no transactions on this account."),
    ...(seeing.length ? [plural(seeing.length, "{names} won't see it any more either.", "{names} won't see it any more either.|several", { names: joined(seeing) })] : []),
    ...(goals ? [plural(goals, "A savings goal on it goes too.", "{n} savings goals on it go too.")] : []),
    ...(cut ? [t("The connection to {bank} ends.", { bank: named(cut) })] : []),
    ...(left ? [plural(left, "One contract was only paid from here. It stays and still counts.", "{n} contracts were only paid from here. They stay and still count.")] : []),
    ...(gone ? [plural(gone, "One contract was only paid from here. It goes too.", "{n} contracts were only paid from here. They go too.")] : []),
    ...(along && loans ? [plural(loans, "The contract of a loan stays and still counts.", "{n} contracts of loans stay and still count.")] : []),
  ].join(" ");
}

/** What archiving an account would keep, or nothing where there is nothing on it. */
export function whatStays(a: Account) {
  const goals = state.goals.some((g) => g.account === a.id);
  if (state.bookings.some((b) => b.account === a.id)) return goals ? t("All transactions and savings goals are kept") : t("All transactions are kept");
  return goals ? t("All savings goals are kept") : undefined;
}
