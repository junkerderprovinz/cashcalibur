import { today } from "./calendar.ts";
import type { Booking } from "./data.ts";
import { farDay } from "./format.ts";
import { t } from "./i18n.ts";
import { shift } from "./notice.ts";
import { state } from "./state.ts";

/** Two years after the purchase, which is what a shop has to stand in for. */
export const usualEnd = (bought: string) => shift(bought, "24m", 1);
export const isRunning = (b: Booking) => !!b.guarantee && b.guarantee >= today();
export const guaranteeSaid = (until: string) => t(until < today() ? "Warranty ended on {day}" : "Warranty until {day}", { day: farDay(until) });
/** What was bought and is under guarantee for no more than a month, the first to end first. */
export const lastChances = () => state.bookings.filter((b) => isRunning(b) && shift(b.guarantee!, "1m", -1) <= today()).sort((a, b) => a.guarantee!.localeCompare(b.guarantee!));
