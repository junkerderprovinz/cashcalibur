import { For, Show, createSignal } from "solid-js";
import { Card } from "@glimstone/solid";
import { confirmed } from "./access.ts";
import { AccountTile } from "./bank-tile.tsx";
import { useBusy } from "./busy.ts";
import type { Account, Person } from "./data.ts";
import { Field } from "./fields.tsx";
import { toClipboard } from "./files.ts";
import { OpenSums } from "./pot.tsx";
import { act, state } from "./state.ts";
import { active, attempt, close, closeWithout, inTurn, isMine, open, say, shareable, tell } from "./store.ts";
import { Portrait } from "./things.tsx";
import { Action, Row, SheetFrame, Tile, saveFoot, steps, type FrameParts } from "./ui.tsx";

const linkOf = (code: string) => `${location.origin}${location.pathname}#/einladung/${code}`;
const copy = (link: string) => toClipboard(link, "Der Link ist kopiert.");
/** Lets somebody else see something, which an old sign-in may only do after the password. */
const share = <T = null,>(command: Parameters<typeof act>[0]) => attempt(confirmed(() => act<T>(command)));
const turned = (list: string[], id: string) => (list.includes(id) ? list.filter((x) => x !== id) : [...list, id]);

function Sees(props: { among: Account[]; value: string[]; onTurn: (id: string) => void }) {
  return (
    <div class="rows">
      <For each={props.among}>
        {(a) => <button type="button" role="switch" aria-checked={props.value.includes(a.id)} class="row" onClick={() => props.onTurn(a.id)}><AccountTile a={a} /><span class="tx"><span class="nm">{a.name}</span><Show when={a.archived ? "Archiviert" : a.bank}>{(sub) => <span class="sb">{sub()}</span>}</Show></span><span class="sw" aria-hidden="true"><i /></span></button>}
      </For>
    </div>
  );
}

const seenBy = (person: string) => state.accounts.filter((a) => a.shared?.includes(person));
function standing(p: Person) {
  if (p.id === state.person.id) return "Das bist du";
  if (!p.joined) return "Eingeladen, aber noch nicht dabei";
  const [first, ...more] = seenBy(p.id);
  return first ? `Sieht ${first.name}${more.length ? ` und ${more.length} mehr` : ""}` : "Sieht nichts von dir";
}
export const nameOf = (p: Person) => p.name || (p.id === state.person.id ? "Du" : "Ohne Namen");

export function People() {
  const alone = () => state.people.length < 2;
  return (
    <div class="stack gap">
      <Card title="Personen" hint={alone() ? undefined : "Jede Person hat ihre eigenen Konten. Die anderen sehen davon nur, was sie freigibt."} hueIndex={0}>
        <Show when={!alone()} fallback={<div class="stack"><Portrait art="p-herz" /><p class="said center">Wer soll CoinRealm noch nutzen? Jede Person bekommt ihre eigenen Konten, und ihr teilt nur, was ihr teilen wollt.</p></div>}>
          <div class="rows"><For each={state.people}>{(p) => <Row name={nameOf(p)} sub={standing(p)} tile={<Tile text={nameOf(p).charAt(0).toUpperCase()} />} onClick={() => open({ kind: "person", id: p.id })} />}</For></div>
        </Show>
      </Card>
      <Show when={state.person.owner}><Action label="Jemanden einladen" glyph="IconAdd" main wide onClick={() => open({ kind: "invite" })} /></Show>
    </div>
  );
}

export function PersonWindow(props: { id: string }) {
  const person = () => state.people.find((p) => p.id === props.id);
  closeWithout(person);
  return <Show when={person()}>{(p) => <Show when={p().id === state.person.id} fallback={<Other p={p()} />}><Myself p={p()} /></Show>}</Show>;
}

function Myself(props: { p: Person }) {
  const { busy, run } = useBusy();
  const [name, setName] = createSignal(props.p.name);
  const save = () => run(async () => {
    if (!(await tell({ do: "callMe", name: name().trim() }))) return;
    close();
    say("Dein Name ist gespeichert.");
  });
  return (
    <SheetFrame title="Dein Name" foot={saveFoot("Speichern", () => void save(), () => busy() || !name().trim())}>
      <div class="stack"><Field label="Name" value={name()} onChange={setName} /><p class="from">So sehen dich die anderen.</p></div>
    </SheetFrame>
  );
}

function Other(props: { p: Person }) {
  const { busy, run } = useBusy();
  const [step, setStep] = createSignal<"sees" | "drop">("sees");
  const mine = () => shareable(props.p.id);
  const turn = (id: string) => inTurn(async () => {
    const a = state.accounts.find((x) => x.id === id);
    return a && share({ do: "share", account: id, with: turned(a.shared!, props.p.id) });
  });
  // Only the newest link is valid, and the server keeps none that it could show again.
  const again = () => run(async () => { const code = await share<string>({ do: "inviteAgain", person: props.p.id }); if (code) await copy(linkOf(code)); });
  const drop = () => run(async () => {
    const name = nameOf(props.p);
    if (!(await tell({ do: "dropPerson", person: props.p.id }))) return;
    close();
    say(`${name} ist nicht mehr dabei.`);
  });
  const parts = steps(step, (at): FrameParts => {
    const name = nameOf(props.p);
    if (at === "drop") return {
      title: `${name} entfernen?`, at,
      back: () => setStep("sees"),
      body: <div class="stack"><OpenSums id={props.p.id} /><p class="said">Alle Konten, die {name} selbst angelegt hat, werden mit ihren Buchungen und Verträgen gelöscht. Auch wer sie mitbenutzt hat, sieht sie dann nicht mehr.</p><p class="said">Konten, die andere für {name} freigegeben haben, bleiben.</p></div>,
      foot: <><Action label="Abbrechen" glyph="IconClose" onClick={close} /><Action label="Entfernen" ask="Wirklich entfernen?" glyph="IconTrash" disabled={busy()} onClick={() => void drop()} /></>,
    };
    return {
      title: name, at,
      body: (
        <div class="stack">
          <Show when={mine().length} fallback={<p class="said">Du hast noch keine eigenen Konten, die du freigeben könntest.</p>}>
            <div class="labelled"><span class="cap">Darf diese Konten sehen</span><Sees among={mine()} value={seenBy(props.p.id).map((a) => a.id)} onTurn={turn} /></div>
            <p class="from">Zu einem Konto gehören auch seine Buchungen und Verträge.</p>
          </Show>
          <Show when={state.person.owner}>
            <Action label="Neuen Einladungslink kopieren" glyph="IconCopy" wide disabled={busy()} onClick={() => void again()} />
            <Action label="Entfernen" glyph="IconTrash" wide onClick={() => setStep("drop")} />
          </Show>
        </div>
      ),
    };
  });
  return <SheetFrame steady title={parts().title!} at={parts().at} back={parts().back} foot={parts().foot}>{parts().body}</SheetFrame>;
}

export function InviteWindow() {
  const { busy, run } = useBusy();
  const nameless = !state.person.name;
  const [own, setOwn] = createSignal("");
  const [name, setName] = createSignal("");
  const [sees, setSees] = createSignal<string[]>([]);
  const [link, setLink] = createSignal<string>();
  const mine = () => active().filter(isMine);
  const invite = () => run(async () => {
    if (nameless && !(await tell({ do: "callMe", name: own().trim() }))) return;
    const made = await share<{ id: string; code: string }>({ do: "invite", name: name().trim(), sees: sees() });
    if (made) setLink(linkOf(made.code));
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
      foot: saveFoot("Einladen", () => void invite(), () => !name().trim() || (nameless && !own().trim()) || busy(), "IconSend"),
      body: (
        <div class="stack">
          <Field label="Name" hint="Wen lädst du ein?" value={name()} onChange={setName} />
          <Show when={nameless}><Field label="Dein Name" hint="Damit man weiß, wer du bist" value={own()} onChange={setOwn} /></Show>
          <Show when={mine().length}>
            <div class="labelled"><span class="cap">Darf diese Konten sehen</span><Sees among={mine()} value={sees()} onTurn={(id) => setSees(turned(sees(), id))} /></div>
            <p class="from">Das kannst du jederzeit ändern. Ohne Freigabe sieht niemand deine Konten.</p>
          </Show>
        </div>
      ),
    };
  });
  return <SheetFrame steady title={parts().title!} at={parts().at} foot={parts().foot}>{parts().body}</SheetFrame>;
}
