import { For, Show, createSignal } from "solid-js";
import { Card } from "@glimstone/solid";
import { confirmed } from "./access.ts";
import { AccountTile } from "./bank-tile.tsx";
import { useBusy } from "./busy.ts";
import type { Account, Person } from "./data.ts";
import { Field } from "./fields.tsx";
import { toClipboard } from "./files.ts";
import { nameOf, others, seers } from "./persons.ts";
import { OpenSums } from "./pot.tsx";
import { act, actAll, state } from "./state.ts";
import { active, attempt, close, closeWithout, inTurn, isMine, open, say, shareable, tell } from "./store.ts";
import { Portrait } from "./things.tsx";
import { Action, Row, SheetFrame, Switch, Tile, saveFoot, steps, type FrameParts } from "./ui.tsx";

const linkOf = (code: string) => `${location.origin}${location.pathname}#/einladung/${code}`;
const copy = (link: string) => toClipboard(link, "Der Link ist kopiert.");
/** Lets somebody in, which an old sign-in may only do after the password. */
const admit = <T,>(command: Parameters<typeof act>[0]) => attempt(confirmed(() => act<T>(command)));
const INVITED = "Eingeladen, aber noch nicht dabei";
export const turned = (list: string[], id: string) => (list.includes(id) ? list.filter((x) => x !== id) : [...list, id]);

function Sees(props: { among: Account[]; value: string[]; onTurn: (id: string) => void }) {
  return (
    <div class="rows">
      <For each={props.among}>{(a) => <Switch label={a.name} sub={(a.archived ? "Archiviert" : a.bank) ?? undefined} tile={<AccountTile a={a} />} checked={props.value.includes(a.id)} onChange={() => props.onTurn(a.id)} />}</For>
    </div>
  );
}

const Face = (props: { p: Person }) => <Tile text={nameOf(props.p).charAt(0).toUpperCase()} />;
/** The step in which somebody says who else sees an account. */
export const Seers = (props: { value: string[]; onTurn: (id: string) => void }) => (
  <>
    <div class="rows"><For each={others()}>{(p) => <Switch label={nameOf(p)} sub={p.joined ? undefined : INVITED} tile={<Face p={p} />} checked={props.value.includes(p.id)} onChange={() => props.onTurn(p.id)} />}</For></div>
    <p class="from">Wer ein Konto sieht, kann darauf auch Buchungen ändern. Umbenennen oder löschen kannst nur du es.</p>
  </>
);
/** Leads to that step. It is only there once somebody else is. */
export const ShareRow = (props: { value: string[]; onClick: () => void }) => <Show when={others().length}><div class="rows"><Row name="Freigeben" sub={seers(props.value)} tile={<Tile glyph="IconAccounts" />} onClick={() => props.onClick()} /></div></Show>;
/** Shows accounts to somebody, or hides them again once every one is shown. */
export const turnFor = (ids: string[], person: string) => inTurn(async () => {
  const list = state.accounts.filter((a) => ids.includes(a.id));
  const all = list.every((a) => a.shared!.includes(person));
  const commands = list.filter((a) => a.shared!.includes(person) === all).map((a) => ({ do: "share", account: a.id, with: turned(a.shared!, person) }));
  await attempt(confirmed(() => actAll(commands)));
});

const seenBy = (person: string) => state.accounts.filter((a) => a.shared?.includes(person));
function standing(p: Person) {
  if (p.id === state.person.id) return "Das bist du";
  if (!p.joined) return INVITED;
  const [first, ...more] = seenBy(p.id);
  return first ? `Sieht ${first.name}${more.length ? ` und ${more.length} mehr` : ""}` : "Sieht nichts von dir";
}

export function People() {
  const alone = () => !others().length;
  return (
    <div class="stack gap">
      <Card title="Personen" hint={alone() ? undefined : "Jede Person hat ihre eigenen Konten. Die anderen sehen davon nur, was sie freigibt."} hueIndex={0}>
        <Show when={!alone()} fallback={<div class="stack"><Portrait art="p-herz" /><p class="said center">Wer soll CoinRealm noch nutzen? Jede Person bekommt ihre eigenen Konten, und ihr teilt nur, was ihr teilen wollt.</p></div>}>
          <div class="rows"><For each={state.people}>{(p) => <Row name={nameOf(p)} sub={standing(p)} tile={<Face p={p} />} onClick={() => open({ kind: "person", id: p.id })} />}</For></div>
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
  // Only the newest link is valid, and the server keeps none that it could show again.
  const again = () => run(async () => { const code = await admit<string>({ do: "inviteAgain", person: props.p.id }); if (code) await copy(linkOf(code)); });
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
            <div class="labelled"><span class="cap">Darf diese Konten sehen</span><Sees among={mine()} value={seenBy(props.p.id).map((a) => a.id)} onTurn={(id) => void turnFor([id], props.p.id)} /></div>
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
    const made = await admit<{ id: string; code: string }>({ do: "invite", name: name().trim(), sees: sees() });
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
