import { For, createSignal, type Accessor } from "solid-js";
import { t } from "./i18n.ts";
import { Action, Row, Tile, steps, type FrameParts } from "./ui.tsx";
import { forwardFoot } from "./way.tsx";

/** A table whose columns nobody could make out, with its first lines. */
export interface Table { columns: string[]; sample: string[][] }
interface Role { id: string; name: string; ask: string; glyph: string; free?: true }
export const DAY: Role = { id: "day", name: t("Date"), ask: t("Where is the date?"), glyph: "IconCalendar" };
export const AMOUNT: Role = { id: "amount", name: t("Amount"), ask: t("Where is the amount?"), glyph: "IconWallet" };
export const NAME: Role = { id: "name", name: t("Name"), ask: t("Where is the name?"), glyph: "IconAccounts" };
export const PURPOSE: Role = { id: "purpose", name: t("Reference"), ask: t("Where is the reference?"), glyph: "IconNote", free: true };
export const CATEGORY: Role = { id: "category", name: t("Category"), ask: t("Where is the category?"), glyph: "IconPie", free: true };
export type Columns = Record<string, number>;

/** Asks which column holds what. The names of the columns come from the file. */
export function askColumns(props: { table: Table; roles: Role[]; back: () => void; done: (columns: Columns) => void; busy: Accessor<boolean> }) {
  const { table, roles } = props;
  const [picked, setPicked] = createSignal<Columns>({});
  const [asked, setAsked] = createSignal<Role>();
  const toList = () => setAsked();
  const example = (i: number) => table.sample.map((line) => line[i]).find(Boolean);
  const label = (i: number) => table.columns[i] || t("Column {n}", { n: i + 1 });
  const pick = (role: Role, i: number) => { setPicked({ ...picked(), [role.id]: i }); toList(); };
  const missing = () => roles.some((r) => !r.free && !(r.id in picked()));
  return steps(asked, (role): FrameParts => {
    if (role)
      return {
        title: role.ask, back: toList, foot: <Action label={t("Back")} glyph="IconBack" onClick={toList} />,
        body: <div class="rows"><For each={table.columns}>{(_, i) => <Row name={label(i())} sub={example(i()) && t("such as {example}", { example: example(i())! })} plain picked={picked()[role.id] === i()} onClick={() => pick(role, i())} />}</For></div>,
      };
    const row = (r: Role) => {
      const at = () => picked()[r.id];
      return <Row name={r.name} sub={at() !== undefined ? t("from “{column}”", { column: label(at()) }) : r.free ? t("not in the file") : t("Choose a column")} ask={at() === undefined && !r.free} tile={<Tile glyph={r.glyph} />} onClick={() => setAsked(r)} />;
    };
    return {
      title: t("Which column is which?"), back: props.back,
      body: <div class="stack"><p class="said">{t("The names of the columns tell me nothing. Please show me what is where.")}</p><div class="rows"><For each={roles}>{row}</For></div></div>,
      foot: forwardFoot(props.back, t("Continue"), "IconForward", () => props.done(picked()), () => props.busy() || missing()),
    };
  });
}
