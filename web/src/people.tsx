import { For, Show, createMemo, createSignal, untrack, type Accessor } from "solid-js";
import { Card } from "@glimstone/solid";
import { confirmed } from "./access.ts";
import { AccountTile } from "./bank-tile.tsx";
import { useBusy } from "./busy.ts";
import type { Account, Figure, Offer, Person } from "./data.ts";
import { goesTo } from "./at-home.ts";
import { Face } from "./face.tsx";
import { Field } from "./fields.tsx";
import { toClipboard } from "./files.ts";
import { savers } from "./goal-end.ts";
import { canShare, invitationFor, linkOf, mailTo, type Message } from "./invitation.ts";
import { answerOf, given, nameOf, others, portraitOf, seers } from "./persons.ts";
import { portraitFrom } from "./photo.ts";
import { pickFile } from "./pick-file.ts";
import { OpenSums } from "./pot.tsx";
import { sentence } from "./refusals.ts";
import { act, actAll, state } from "./state.ts";
import { active, attempt, close, closeWithout, inTurn, isMine, open, say, shareable, tell } from "./store.ts";
import { Portrait } from "./things.tsx";
import { Action, Row, SheetFrame, Switch, Tile, saveFoot, steps, type FrameParts } from "./ui.tsx";

/** Lets somebody in, which an old sign-in may only do after the password. */
const admit = <T,>(command: Parameters<typeof act>[0]) => attempt(confirmed(() => act<T>(command)));
const INVITED = "Eingeladen, aber noch nicht dabei";
export const turned = (list: string[], id: string) => (list.includes(id) ? list.filter((x) => x !== id) : [...list, id]);

function Sees(props: { among: Account[]; value: string[]; person?: string; onTurn: (id: string) => void }) {
  return (
    <div class="rows">
      <For each={props.among}>{(a) => <Switch label={a.name} sub={(props.person && answerOf(props.person, [a])) ?? (a.archived ? "Archiviert" : a.bank) ?? undefined} tile={<AccountTile a={a} />} checked={props.value.includes(a.id)} onChange={() => props.onTurn(a.id)} />}</For>
    </div>
  );
}

/** The step in which somebody says who else sees these accounts, or saves for a goal. */
export const Seers = (props: { value: string[]; of?: Account[]; note?: string; onTurn: (id: string) => void }) => (
  <>
    <div class="rows"><For each={others()}>{(p) => <Switch label={nameOf(p)} sub={p.joined ? answerOf(p.id, props.of ?? []) : INVITED} tile={<Face p={p} name={nameOf(p)} />} checked={props.value.includes(p.id)} onChange={() => props.onTurn(p.id)} />}</For></div>
    <p class="from">{props.note ?? "Wer neu dazukommt, wird vorher gefragt. Wer ein Konto sieht, kann darauf auch Buchungen ändern. Umbenennen oder löschen kannst nur du es."}</p>
  </>
);
/** Leads to that step. It is only there once somebody else is. */
export const ShareRow = (props: { value: string[]; sub?: string; onClick: () => void }) => <Show when={others().length}><div class="rows"><Row name="Freigeben" sub={props.sub ?? seers(props.value)} tile={<Tile glyph="IconAccounts" />} onClick={() => props.onClick()} /></div></Show>;
/** Offers accounts to somebody, or takes them back once every one is offered. */
export const turnFor = (ids: string[], person: string) => inTurn(async () => {
  const list = state.accounts.filter((a) => ids.includes(a.id));
  const all = list.every((a) => given(a).includes(person));
  const commands = list.filter((a) => given(a).includes(person) === all).map((a) => ({ do: "share", account: a.id, with: turned(given(a), person) }));
  await attempt(confirmed(() => actAll(commands)));
});

const seenBy = (person: string) => state.accounts.filter((a) => a.shared?.includes(person));
function standing(p: Person) {
  if (p.id === state.person.id) return p.name ? "Das bist du" : "Name und Bild";
  if (!p.joined) return INVITED;
  const [first, ...more] = seenBy(p.id);
  if (first) return `Sieht ${first.name}${more.length ? ` und ${more.length} mehr` : ""}`;
  return state.accounts.some((a) => a.asked?.includes(p.id)) ? "Hat noch nicht geantwortet" : "Sieht nichts von dir";
}

export function People() {
  const alone = () => !others().length;
  return (
    <div class="stack gap">
      <Card title="Personen" hint={alone() ? undefined : "Jede Person hat ihre eigenen Konten. Die anderen sehen davon nur, was sie freigibt."} hueIndex={0}>
        <div class="stack">
          <div class="rows"><For each={state.people}>{(p) => <Row name={nameOf(p)} sub={standing(p)} tile={<Face p={p} name={nameOf(p)} />} onClick={() => open({ kind: "person", id: p.id })} />}</For></div>
          <Show when={alone()}><Portrait art="p-herz" /><p class="said center">Wer soll CoinRealm noch nutzen? Jede Person bekommt ihre eigenen Konten, und ihr teilt nur, was ihr teilen wollt.</p></Show>
        </div>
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

type Picture = "none" | { photo: string; figure?: Figure };
const bare = (dataUrl: string) => dataUrl.slice(dataUrl.indexOf(",") + 1);
/** The step in which a person gets a name and a picture. Building one is a step of its own, which is only loaded when somebody goes there. */
function looks(p: Accessor<Person>, title: string, done: () => void, back?: () => void) {
  const { busy, run } = useBusy();
  const [name, setName] = createSignal(p().name);
  const [picked, setPicked] = createSignal<Picture>();
  const [builder, setBuilder] = createSignal<typeof import("./builder.tsx")>();
  const shown = (): Person => { const x = picked(); return x ? { ...p(), figure: undefined, photo: undefined, ...(x !== "none" && x) } : p(); };
  const build = () => run(() => import("./builder.tsx").then(setBuilder, () => say(sentence("offline"))));
  const choose = () => run(async () => {
    const file = await pickFile("image/*");
    if (!file) return;
    const photo = await portraitFrom(file);
    if (photo) setPicked({ photo }); else say(sentence("picture_unknown"));
  });
  const save = () => run(async () => {
    const x = picked();
    const picture = typeof x !== "object" ? x : x.figure ? { figure: { parts: x.figure, image: bare(x.photo) } } : { photo: bare(x.photo) };
    if (!(await tell({ do: "putPerson", id: p().id, name: name().trim(), picture }))) return;
    done();
    say("Gespeichert.");
  });
  return steps(builder, (loaded): FrameParts => (loaded ? {
    title: "Figur bauen", at: "build", roomy: true, back: () => setBuilder(),
    body: <loaded.Builder recipe={shown().figure} onTake={(figure, photo) => { setPicked({ figure, photo }); setBuilder(); }} />,
  } : {
    title, at: "looks", back,
    foot: saveFoot("Speichern", () => void save(), () => busy() || !name().trim()),
    body: (
      <div class="stack">
        <span class="portrait"><Face p={shown()} name={name().trim() || nameOf(p())} /></span>
        <Field label="Name" value={name()} onChange={setName} />
        <div class="oneline">
          <Action label="Figur bauen" glyph="IconPencil" disabled={busy()} onClick={() => void build()} />
          <Action label="Foto" glyph="IconFileImage" disabled={busy()} onClick={() => void choose()} />
          <Show when={portraitOf(shown())}><Action label="Ohne Bild" glyph="IconClose" onClick={() => setPicked("none")} /></Show>
        </div>
      </div>
    ),
  }));
}

function Myself(props: { p: Person }) {
  const parts = looks(() => props.p, "Dein Profil", close);
  return <SheetFrame title={parts().title!} at={parts().at} back={parts().back} roomy={parts().roomy} foot={parts().foot}>{parts().body}</SheetFrame>;
}

async function share(message: Message) {
  try {
    await navigator.share(message);
  } catch (e) {
    // Closing the choice of apps ends up here as well.
    if ((e as Error).name !== "AbortError") say("Das Teilen hat nicht geklappt. Kopier den Link und verschick ihn von Hand.");
  }
}
/** The step with a new link, which the user sends on their own. */
function sending(name: string, link: string, back?: () => void): FrameParts {
  const message = invitationFor(name, link);
  const shares = canShare(navigator, message);
  const copy = <Action label="Link kopieren" glyph="IconCopy" main={!shares} onClick={() => void toClipboard(link, "Der Link ist kopiert.")} />;
  return {
    title: `Einladung für ${name}`, at: "sent", back,
    foot: (
      <>
        <Action label="Fertig" glyph="IconCheck" onClick={close} />
        <Show when={shares} fallback={<><Action label="Per E-Mail" glyph="IconMail" onClick={() => { location.href = mailTo(message); }} />{copy}</>}>{copy}<Action label="Link teilen" glyph="IconSend" main onClick={() => void share(message)} /></Show>
      </>
    ),
    body: (
      <div class="stack">
        <Portrait art="p-herz" /><p class="said center">Schick {name} diesen Link. Damit wird der eigene Zugang eingerichtet.</p><p class="note center link">{link}</p>
        <p class="from center">Der Link gilt sieben Tage und nur ein einziges Mal.</p>
        <Show when={goesTo(location.href) === null}><p class="from center">Er öffnet sich nur, wenn {name} in deinem WLAN ist oder ein VPN dorthin hat.</p></Show>
      </div>
    ),
  };
}

function Other(props: { p: Person }) {
  const { busy, run } = useBusy();
  const [step, setStep] = createSignal<"sees" | "looks" | "drop" | { link: string }>("sees");
  const mine = () => shareable(props.p.id);
  const start = () => setStep("sees");
  // Only the newest link is valid, and the server keeps none that it could show again.
  const again = () => run(async () => { const code = await admit<string>({ do: "inviteAgain", person: props.p.id }); if (code) setStep({ link: linkOf(code) }); });
  const drop = () => run(async () => {
    const name = nameOf(props.p);
    if (!(await tell({ do: "dropPerson", person: props.p.id }))) return;
    close();
    say(`${name} ist nicht mehr dabei.`);
  });
  const parts = steps(step, (at): FrameParts | Accessor<FrameParts> => {
    const name = nameOf(props.p);
    if (typeof at === "object") return sending(name, at.link, start);
    if (at === "looks") return looks(() => props.p, "Name und Bild", start, start);
    if (at === "drop") return {
      title: `${name} entfernen?`, at,
      back: start,
      body: <div class="stack"><OpenSums id={props.p.id} /><p class="said">Alle Konten, die {name} selbst angelegt hat, werden mit ihren Buchungen und Verträgen gelöscht. Auch wer sie mitbenutzt hat, sieht sie dann nicht mehr.</p><p class="said">Konten, die andere für {name} freigegeben haben, bleiben.</p><Show when={state.goals.some((g) => savers(g).includes(props.p.id))}><p class="said">Was {name} für eure Sparziele zurückgelegt hat, zählt dort nicht mehr mit.</p></Show></div>,
      foot: <><Action label="Abbrechen" glyph="IconClose" onClick={close} /><Action label="Entfernen" ask="Wirklich entfernen?" glyph="IconTrash" disabled={busy()} onClick={() => void drop()} /></>,
    };
    return {
      title: name, at,
      body: (
        <div class="stack">
          <Show when={state.person.owner}><div class="rows"><Row name="Name und Bild" tile={<Face p={props.p} name={name} />} onClick={() => setStep("looks")} /></div></Show>
          <Show when={mine().length} fallback={<p class="said">Du hast noch keine eigenen Konten, die du freigeben könntest.</p>}>
            <div class="labelled"><span class="cap">Darf diese Konten sehen</span><Sees among={mine()} person={props.p.id} value={mine().filter((a) => given(a).includes(props.p.id)).map((a) => a.id)} onTurn={(id) => void turnFor([id], props.p.id)} /></div>
            <p class="from">Zu einem Konto gehören auch seine Buchungen und Verträge. {name} wird vorher gefragt.</p>
          </Show>
          <Show when={state.person.owner}>
            <Action label="Neuer Einladungslink" glyph="IconLink" wide disabled={busy()} onClick={() => void again()} />
            <Action label="Entfernen" glyph="IconTrash" wide onClick={() => setStep("drop")} />
          </Show>
        </div>
      ),
    };
  });
  return <SheetFrame steady title={parts().title!} at={parts().at} back={parts().back} roomy={parts().roomy} foot={parts().foot}>{parts().body}</SheetFrame>;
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
    if (nameless && !(await tell({ do: "putPerson", id: state.person.id, name: own().trim() }))) return;
    const made = await admit<{ id: string; code: string }>({ do: "invite", name: name().trim(), sees: sees() });
    if (made) setLink(linkOf(made.code));
  });
  const parts = steps(link, (link): FrameParts => {
    if (link) return sending(name().trim(), link);
    return {
      title: "Jemanden einladen", at: "form",
      foot: saveFoot("Einladen", () => void invite(), () => !name().trim() || (nameless && !own().trim()) || busy(), "IconSend"),
      body: (
        <div class="stack">
          <Field label="Name" hint="Wen lädst du ein?" value={name()} onChange={setName} />
          <Show when={nameless}><Field label="Dein Name" hint="Damit man weiß, wer du bist" value={own()} onChange={setOwn} /></Show>
          <p class="from">Danach bekommst du einen Link, den du selbst verschickst.</p>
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

/** Asks whether the user wants to see what somebody would like to show them, one account after the other. */
export function OfferWindow(props: { id: string }) {
  const { busy, run } = useBusy();
  const [id, setId] = createSignal(untrack(() => props.id));
  const offer = createMemo<Offer | undefined>((shown) => state.offers.find((o) => o.account === id()) ?? (busy() ? shown : undefined));
  closeWithout(offer);
  const from = () => { const p = state.people.find((x) => x.id === offer()?.from); return p ? nameOf(p) : "Jemand"; };
  const answer = (agree: boolean) => run(async () => {
    const { account, name } = offer()!;
    if (!(await tell({ do: "answerOffer", account, agree }))) return;
    say(agree ? `${name} steht jetzt bei deinen Konten.` : `In Ordnung, du siehst ${name} nicht.`);
    if (state.offers.length) setId(state.offers[0].account);
  });
  return (
    <Show when={offer()}>
      {(o) => (
        <SheetFrame title="Möchtest du dieses Konto sehen?" at={o().account} foot={<><Action label="Nein" glyph="IconClose" disabled={busy()} onClick={() => void answer(false)} /><Action label="Ja" glyph="IconCheck" main disabled={busy()} onClick={() => void answer(true)} /></>}>
          <div class="stack">
            <p class="said">{from()} möchte dir das Konto {o().name} zeigen. Du siehst dann auch die Buchungen und Verträge darauf.</p>
            <p class="from">{from()} erfährt, wie du dich entscheidest.</p>
          </div>
        </SheetFrame>
      )}
    </Show>
  );
}
