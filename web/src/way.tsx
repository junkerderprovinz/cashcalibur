import { Show, createMemo, on, type Accessor } from "solid-js";
import { plainName } from "./data.ts";
import { send } from "./state.ts";
import { active, attempt, typeOf } from "./store.ts";
import { Action, type FrameParts } from "./ui.tsx";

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
const keptByHand = () => active().some((a) => a.bank === null && ["giro", "sparen"].includes(typeOf(a)));
/** A bank finds an account that is here already by its IBAN, and only a statement brings that. */
export const HandHint = () => <Show when={keptByHand()}><p class="note">Führst du das Konto hier schon von Hand? Dann lies dort erst einen Kontoauszug mit IBAN ein, sonst hast du es danach doppelt.</p></Show>;
/** Resolves to the name the bank has got here. With `again` it renews the access of the bank with that name. */
export const connectBank = (way: string, name: string, fields: Record<string, string>, again?: string) => attempt(send<string>("banks", { way, name: again ?? name, renew: !!again, fields }));
