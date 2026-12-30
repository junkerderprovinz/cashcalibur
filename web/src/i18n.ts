import { componentText } from "@glimstone/core";
import type { JSX } from "solid-js";
import { de } from "./languages/de.ts";
import { NAMES } from "./languages/names.ts";

export type Language = "en" | "de";
/** An English sentence of the app. A part after a bar tells two uses of the same words apart and is never shown. */
export type Message = keyof typeof de;
type Values = Record<string, string | number>;

const KEPT = "cashcalibur-language";
const SPOKEN: Language[] = ["en", "de"];
const spoken = (code?: string | null) => SPOKEN.find((l) => code?.toLowerCase().startsWith(l));

/** Stays the same until the page loads again, so tables made on the first load may hold words. */
export const language: Language = spoken(globalThis.localStorage?.getItem(KEPT)) ?? spoken(navigator.language) ?? "en";
export const locale = { en: "en-GB", de: "de-DE" }[language];
/** The words of the shared components. */
export const COMPONENTS = componentText(language);

export function speak(next: string) {
  localStorage.setItem(KEPT, next);
  location.reload();
}

const wording = (message: Message): string => (language === "de" ? de[message] : message.split("|")[0]);

export function t(message: Message, values?: Values) {
  const text = wording(message);
  return values ? text.replace(/\{(\w+)\}/g, (whole, name) => String(values[name] ?? whole)) : text;
}

/** Picks the wording for one or for any other number and fills in {n}. */
export const plural = (n: number, one: Message, other: Message, values?: Values) => t(n === 1 ? one : other, { n: n.toLocaleString(locale), ...values });

/** A sentence with elements in the places of its values. */
export const filled = (message: Message, values: Record<string, JSX.Element>): JSX.Element =>
  wording(message).split(/\{(\w+)\}/).map((part, i) => (i % 2 ? values[part] : part));

/** The name of a category, an account or a picture. The ones CashCalibur brings along are stored in German. */
export const named = (name: string) => (language === "de" ? name : NAMES[name] ?? name);
