import type { BankWay } from "./data.ts";
import { WAY_MARKS } from "./way-marks.ts";

/** A service that reaches banks where Enable Banking and FinTS do not. `said` tells which banks it reaches and where the keys come from, `fields` what it hands out. */
export interface Route { id: keyof typeof WAY_MARKS & BankWay; name: string; said: string; fields: string[]; from?: string }
export const ROUTES: Route[] = [
  { id: "simplefin", name: "SimpleFIN", said: "SimpleFIN erreicht Banken in den USA und Kanada. Verbinde deine bei SimpleFIN Bridge und lass dir dort ein Setup-Token geben. Damit kann die App nur lesen.", fields: ["Setup-Token"], from: "SimpleFIN kostet 1,50 $ im Monat oder 15 $ im Jahr." },
  { id: "lunchflow", name: "Lunch Flow", said: "Lunch Flow erreicht Banken in Amerika, Großbritannien und Teilen Asiens. Verbinde deine dort und leg einen API-Key an.", fields: ["API-Key"], from: "Lunch Flow kostet ab 34,99 $ im Jahr. Dabei sind auch Neuseeland und Brasilien." },
  { id: "snaptrade", name: "SnapTrade", said: "Leg bei SnapTrade ein persönliches Konto an. Danach verbindest du dort dein Depot.", fields: ["Client-ID", "Consumer-Key"], from: "Für dich selbst ist es kostenlos, bis zu 20 Verbindungen." },
  { id: "akahu", name: "Akahu", said: "Akahu erreicht Banken in Neuseeland. Leg bei Akahu eine persönliche App an. Dort stehen beide Token.", fields: ["App-Token", "User-Token"], from: "Für dich selbst ist es kostenlos." },
  { id: "pluggy", name: "Pluggy", said: "Pluggy erreicht Banken in Brasilien. Verbinde deine im Pluggy Passport und gib sie dort unter API-Zugang frei.", fields: ["Client-ID", "Client-Secret", "Item-ID der Bank"], from: "Für dich selbst ist es kostenlos." },
  { id: "up", name: "Up", said: "Up ist selbst eine Bank in Australien. Dein persönliches Token bekommst du im Entwicklerbereich von Up.", fields: ["Persönliches Token"] },
  { id: "monobank", name: "Monobank", said: "Monobank ist selbst eine Bank in der Ukraine. Dein Token bekommst du auf der API-Seite von Monobank.", fields: ["Token"] },
];
