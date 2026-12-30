import { accounts } from "./de/accounts.ts";
import { common } from "./de/common.ts";
import { money } from "./de/money.ts";
import { plans } from "./de/plans.ts";
import { shell } from "./de/shell.ts";

/** The German wording of every sentence, by its English one. Each area of the app keeps a file of its own. */
export const AREAS = { common, shell, money, accounts, plans };
export const de = { ...common, ...shell, ...money, ...accounts, ...plans };
