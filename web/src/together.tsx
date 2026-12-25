import { For, Show, createSignal, untrack } from "solid-js";
import { Card } from "@glimstone/solid";
import { confirmed } from "./access.ts";
import { AccountTile } from "./bank-tile.tsx";
import { useBusy } from "./busy.ts";
import type { Account } from "./data.ts";
import { Field } from "./fields.tsx";
import { toClipboard } from "./files.ts";
import { everyday } from "./sorts.ts";
import { act, state } from "./state.ts";
import { active, attempt, close, inTurn, open, say, shareable, tell } from "./store.ts";
import { Portrait } from "./things.tsx";
import { Action, Row, SheetFrame, saveFoot, steps, type FrameParts } from "./ui.tsx";

const linkOf = (code: string) => `${location.origin}${location.pathname}#/einladung/${code}`;
const copy = (link: string) => toClipboard(link, "Der Link ist kopiert.");
/** Lets somebody else see something, which an old sign-in may only do after the password. */
const share = <T = null,>(command: Parameters<typeof act>[0]) => attempt(confirmed(() => act<T>(command)));

function Sees(props: { among: Account[]; value: string[]; onTurn: (id: string) => void }) {
  return (
    <div class="rows">
      <For each={props.among}>
        {(a) => <button type="button" role="switch" aria-checked={props.value.includes(a.id)} class="row" onClick={() => props.onTurn(a.id)}><AccountTile a={a} /><span class="tx"><span class="nm">{a.name}</span><Show when={a.archived ? "Archiviert" : a.bank}>{(sub) => <span class="sb">{sub()}</span>}</Show></span><span class="sw" aria-hidden="true"><i /></span></button>}
      </For>
    </div>
  );
}
const turned = (list: string[], id: string) => (list.includes(id) ? list.filter((x) => x !== id) : [...list, id]);

export function Together() {
  const { busy, run } = useBusy();
  const invited = () => (
    <div class="stack gap">
      <Card title="Gemeinsam" hueIndex={0}>
        <div class="rows"><For each={active()}>{(a) => <Row name={a.name} sub={a.bank ?? undefined} tile={<AccountTile a={a} />} />}</For></div>
      </Card>
      <p class="from">Diese Konten seht ihr beide.</p>
    </div>
  );
  const alone = () => (
    <div class="stack gap">
      <Card title="Gemeinsam" hueIndex={0}>
        <div class="stack">
          <Portrait art="p-herz" />
          <p class="said center">Führt ihr den Haushalt gemeinsam? Lad eine zweite Person ein. Du suchst aus, welche Konten sie sieht, der Rest bleibt bei dir.</p>
        </div>
      </Card>
      <Action label="Jemanden einladen" glyph="IconAdd" main wide onClick={() => open({ kind: "invite" })} />
    </div>
  );
  const turn = (id: string) => inTurn(async () => state.partner && share({ do: "sees", sees: turned(state.partner.sees, id) }));
  // Only the newest link is valid, and the server keeps none that it could show again.
  const again = () => run(async () => { const code = await share<string>({ do: "inviteAgain" }); if (code) await copy(linkOf(code)); });
  const drop = (name: string) => run(async () => { if (await tell({ do: "dropPartner" })) say(`${name} sieht deine Konten nicht mehr.`); });
  return (
    <Show when={state.person.owner} fallback={invited()}>
      <Show when={state.partner} fallback={alone()}>
        {(partner) => (
          <div class="stack gap">
            <Card title={`Das sieht ${partner().name}`} hint="Zu diesen Konten gehören auch ihre Buchungen und Verträge. Was hier aus ist, taucht bei der anderen Person nirgends auf." hueIndex={0}>
              <Sees among={shareable(partner().sees)} value={partner().sees} onTurn={turn} />
            </Card>
            <div class="pair">
              <Action label="Link kopieren" glyph="IconCopy" wide disabled={busy()} onClick={again} />
              <Action label="Zugang entfernen" ask="Wirklich entfernen?" glyph="IconTrash" wide disabled={busy()} onClick={() => drop(partner().name)} />
            </div>
          </div>
        )}
      </Show>
    </Show>
  );
}

export function InviteWindow() {
  const { busy, run } = useBusy();
  const [name, setName] = createSignal("");
  const [sees, setSees] = createSignal(untrack(() => active().filter((a) => a.kind === "giro" && everyday(a) !== undefined).slice(0, 1).map((a) => a.id)));
  const [link, setLink] = createSignal<string>();
  const invite = () => run(async () => {
    const code = await share<string>({ do: "invite", name: name().trim(), sees: sees() });
    if (code) setLink(linkOf(code));
  });
  const parts = steps(link, (link): FrameParts => {
    if (link) {
      const who = name().trim();
      return {
        title: `Einladung für ${who}`, at: "sent",
        foot: <><Action label="Fertig" glyph="IconCheck" onClick={close} /><Action label="Link kopieren" glyph="IconCopy" main onClick={() => copy(link)} /></>,
        body: <div class="stack"><Portrait art="p-herz" /><p class="said center">Schick {who} diesen Link. Damit wird der eigene Zugang eingerichtet.</p><p class="note center link">{link}</p><p class="from center">Der Link gilt sieben Tage und nur ein einziges Mal.</p></div>,
      };
    }
    return {
      title: "Jemanden einladen", at: "form",
      foot: saveFoot("Einladen", invite, () => !name().trim() || !sees().length || busy(), "IconSend"),
      body: (
        <div class="stack">
          <Field label="Name" hint="Wen lädst du ein?" value={name()} onChange={setName} />
          <div class="labelled"><span class="cap">Gemeinsame Konten</span><Sees among={active()} value={sees()} onTurn={(id) => setSees(turned(sees(), id))} /></div>
          <Show when={!sees().length}><p class="note" role="status">Mindestens ein Konto muss an sein.</p></Show>
        </div>
      ),
    };
  });
  return <SheetFrame steady title={parts().title!} at={parts().at} foot={parts().foot}>{parts().body}</SheetFrame>;
}
