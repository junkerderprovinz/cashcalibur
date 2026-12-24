import { For, createSignal, type Accessor } from "solid-js";
import { Action, Row, Tile, steps, type FrameParts } from "./ui.tsx";
import { forwardFoot } from "./way.tsx";

/** A table whose columns nobody could make out, with its first lines. */
export interface Table { columns: string[]; sample: string[][] }
interface Role { id: string; name: string; ask: string; glyph: string; free?: true }
export const DAY: Role = { id: "day", name: "Datum", ask: "Wo steht das Datum?", glyph: "IconCalendar" };
export const AMOUNT: Role = { id: "amount", name: "Betrag", ask: "Wo steht der Betrag?", glyph: "IconWallet" };
export const NAME: Role = { id: "name", name: "Name", ask: "Wo steht der Name?", glyph: "IconAccounts" };
export const PURPOSE: Role = { id: "purpose", name: "Verwendungszweck", ask: "Wo steht der Verwendungszweck?", glyph: "IconNote", free: true };
export const CATEGORY: Role = { id: "category", name: "Kategorie", ask: "Wo steht die Kategorie?", glyph: "IconPie", free: true };
export type Columns = Record<string, number>;

/** Asks which column holds what. The names of the columns come from the file. */
export function askColumns(props: { table: Table; roles: Role[]; back: () => void; done: (columns: Columns) => void; busy: Accessor<boolean> }) {
  const { table, roles } = props;
  const [picked, setPicked] = createSignal<Columns>({});
  const [asked, setAsked] = createSignal<Role>();
  const toList = () => setAsked();
  const example = (i: number) => table.sample.map((line) => line[i]).find(Boolean);
  const label = (i: number) => table.columns[i] || `Spalte ${i + 1}`;
  const pick = (role: Role, i: number) => { setPicked({ ...picked(), [role.id]: i }); toList(); };
  const missing = () => roles.some((r) => !r.free && !(r.id in picked()));
  return steps(asked, (role): FrameParts => {
    if (role)
      return {
        title: role.ask, back: toList, foot: <Action label="Zurück" glyph="IconBack" onClick={toList} />,
        body: <div class="rows"><For each={table.columns}>{(_, i) => <Row name={label(i())} sub={example(i()) && `etwa ${example(i())}`} plain picked={picked()[role.id] === i()} onClick={() => pick(role, i())} />}</For></div>,
      };
    const row = (r: Role) => {
      const at = () => picked()[r.id];
      return <Row name={r.name} sub={at() !== undefined ? `aus „${label(at())}“` : r.free ? "nicht dabei" : "Spalte wählen"} ask={at() === undefined && !r.free} tile={<Tile glyph={r.glyph} />} onClick={() => setAsked(r)} />;
    };
    return {
      title: "Welche Spalte ist was?", back: props.back,
      body: <div class="stack"><p class="said">Die Namen der Spalten sagen mir nichts. Zeig mir bitte, wo was steht.</p><div class="rows"><For each={roles}>{row}</For></div></div>,
      foot: forwardFoot(props.back, "Weiter", "IconForward", () => props.done(picked()), () => props.busy() || missing()),
    };
  });
}
