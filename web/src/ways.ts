import type { BankWay } from "./data.ts";
import { t } from "./i18n.ts";
import { WAY_MARKS } from "./way-marks.ts";

/** A service that reaches banks where Enable Banking and FinTS do not. `said` tells which banks it reaches and where the keys come from, `fields` what it hands out. */
export interface Route { id: keyof typeof WAY_MARKS & BankWay; name: string; said: string; fields: string[]; from?: string }
export const ROUTES: Route[] = [
  { id: "simplefin", name: "SimpleFIN", said: t("SimpleFIN reaches banks in the US and Canada. Connect yours at SimpleFIN Bridge and get a setup token there. It only lets the app read."), fields: [t("Setup token")], from: t("SimpleFIN costs $1.50 a month or $15 a year.") },
  { id: "lunchflow", name: "Lunch Flow", said: t("Lunch Flow reaches banks in the Americas, the UK and parts of Asia. Connect yours there and create an API key."), fields: [t("API key")], from: t("Lunch Flow costs from $34.99 a year. New Zealand and Brazil are covered too.") },
  { id: "snaptrade", name: "SnapTrade", said: t("Create a personal account at SnapTrade. Then connect your investment account there."), fields: [t("Client ID"), t("Consumer key")], from: t("It's free for your own use, up to 20 connections.") },
  { id: "akahu", name: "Akahu", said: t("Akahu reaches banks in New Zealand. Create a personal app at Akahu. You'll find both tokens there."), fields: [t("App token"), t("User token")], from: t("It's free for your own use.") },
  { id: "pluggy", name: "Pluggy", said: t("Pluggy reaches banks in Brazil. Connect yours in Pluggy Passport and share it there under API access."), fields: [t("Client ID"), t("Client secret"), t("Item ID of the bank")], from: t("It's free for your own use.") },
  { id: "up", name: "Up", said: t("Up is itself a bank in Australia. You get your personal token in the developer area of Up."), fields: [t("Personal token")] },
  { id: "monobank", name: "Monobank", said: t("Monobank is itself a bank in Ukraine. You get your token on the API page of Monobank."), fields: [t("Token")] },
];
