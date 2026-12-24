import type { BankWay } from "./data.ts";
import { WAY_MARKS } from "./way-marks.ts";

/** A service that reaches banks where Enable Banking and FinTS do not. `said` tells where the keys come from, `fields` what it hands out. */
export interface Route { id: keyof typeof WAY_MARKS & BankWay; name: string; where: string; said: string; fields: string[]; from?: string }
export const ROUTES: Route[] = [
  { id: "simplefin", name: "SimpleFIN", where: "USA und Kanada", said: "Verbinde deine Banken bei SimpleFIN Bridge und lass dir dort ein Setup-Token geben. Damit kann die App nur lesen.", fields: ["Setup-Token"], from: "SimpleFIN kostet 1,50 $ im Monat oder 15 $ im Jahr." },
  { id: "lunchflow", name: "Lunch Flow", where: "Amerika, Asien, UK", said: "Verbinde deine Banken bei Lunch Flow und leg dort einen API-Key an.", fields: ["API-Key"], from: "Lunch Flow kostet ab 34,99 $ im Jahr. Dabei sind auch Neuseeland, Brasilien und Teile Asiens." },
  { id: "snaptrade", name: "SnapTrade", where: "Depots bei Brokern", said: "Leg bei SnapTrade ein persönliches Konto an. Danach verbindest du dort dein Depot.", fields: ["Client-ID", "Consumer-Key"], from: "Für dich selbst ist es kostenlos, bis zu 20 Verbindungen." },
  { id: "akahu", name: "Akahu", where: "Neuseeland", said: "Leg bei Akahu eine persönliche App an. Dort stehen beide Token.", fields: ["App-Token", "User-Token"], from: "Für dich selbst ist es kostenlos." },
  { id: "pluggy", name: "Pluggy", where: "Brasilien", said: "Verbinde deine Bank im Pluggy Passport und gib sie dort unter API-Zugang frei.", fields: ["Client-ID", "Client-Secret", "Item-ID der Bank"], from: "Für dich selbst ist es kostenlos." },
  { id: "up", name: "Up", where: "Australien", said: "Up ist selbst eine Bank. Dein persönliches Token bekommst du im Entwicklerbereich von Up.", fields: ["Persönliches Token"] },
  { id: "monobank", name: "Monobank", where: "Ukraine", said: "Monobank ist selbst eine Bank. Dein Token bekommst du auf der API-Seite von Monobank.", fields: ["Token"] },
];
