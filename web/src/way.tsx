import { Show, createMemo, on, type Accessor } from "solid-js";
import { plainName } from "./data.ts";
import { send } from "./state.ts";
import { attempt } from "./store.ts";
import { Action, type FrameParts } from "./ui.tsx";
import { byHand } from "./whose.ts";

/** What the steps of a connection need to know. `bank` is one that is here already and asks for its access again. */
export interface Way { back: () => void; done: (name: string) => void; bank?: string }
/** The name to look a bank up by. */
export const lookedFor = (way: Way) => plainName(way.bank ?? "");
type Parts = Accessor<FrameParts>;

/** Steps that have steps of their own. */
export const walk = <T,>(step: Accessor<T>, draw: (step: T) => Parts): Parts => {
  const at = createMemo(on(step, draw));
  return () => at()();
};
export const forwardFoot = (back: () => void, label: string, glyph: string, go: () => void, off: Accessor<boolean> = () => false) => (
  <><Action label="Zurück" glyph="IconBack" onClick={back} /><Action label={label} glyph={glyph} main disabled={off()} onClick={go} /></>
);
/** What stands in the place of a setup that is the owner's to do. */
export const ownersPart = (title: string, back: () => void, missing: string): FrameParts => ({
  title, back,
  body: <p class="said">{missing} fehlt hier noch. Frag am besten, wer CashCalibur eingerichtet hat. Danach kannst du deine Bank verbinden.</p>,
  foot: <Action label="Zurück" glyph="IconBack" onClick={back} />,
});
export const HandHint = () => <Show when={byHand().length}><p class="note">Führst du das Konto hier schon von Hand? Nach dem Verbinden kannst du es auswählen, dann hast du es nicht doppelt.</p></Show>;
/** Resolves to the name the bank has got here. With `again` it renews the access of the bank with that name. */
export const connectBank = (way: string, name: string, fields: Record<string, string>, again?: string) => attempt(send<string>("banks", { way, name: again ?? name, renew: !!again, fields }));
