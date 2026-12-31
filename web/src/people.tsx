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
import { named, t } from "./i18n.ts";
import { canShare, invitationFor, linkOf, mailTo, type Message } from "./invitation.ts";
import { answerOf, given, nameOf, others, portraitOf, seers } from "./persons.ts";
import { portraitFrom } from "./photo.ts";
import { pickFile } from "./pick-file.ts";
import { OpenSums } from "./pot.tsx";
import { sentence } from "./refusals.ts";
import { act, actAll, state } from "./state.ts";
import { active, attempt, close, closeWithout, inTurn, isMine, open, say, shareable, tell } from "./store.ts";
import { Portrait } from "./things.tsx";
import { Action, Cap, Row, SheetFrame, Switch, Tile, saveFoot, steps, type FrameParts } from "./ui.tsx";

/** Lets somebody in, which an old sign-in may only do after the password. */
const admit = <T,>(command: Parameters<typeof act>[0]) => attempt(confirmed(() => act<T>(command)));
const INVITED = t("Invited, but not here yet");
export const turned = (list: string[], id: string) => (list.includes(id) ? list.filter((x) => x !== id) : [...list, id]);

function Sees(props: { among: Account[]; value: string[]; person?: string; onTurn: (id: string) => void }) {
  return (
    <div class="rows">
      <For each={props.among}>{(a) => <Switch label={named(a.name)} sub={(props.person && answerOf(props.person, [a])) ?? (a.archived ? t("Archived") : a.bank && named(a.bank)) ?? undefined} tile={<AccountTile a={a} />} checked={props.value.includes(a.id)} onChange={() => props.onTurn(a.id)} />}</For>
    </div>
  );
}

export const SEEING = t("Anyone new is asked first. Whoever sees an account can also change transactions on it. Only you can rename or delete it.");
/** The step in which somebody says who else sees these accounts, or saves for a goal. */
export const Seers = (props: { value: string[]; of?: Account[]; onTurn: (id: string) => void }) => (
    <div class="rows"><For each={others()}>{(p) => <Switch label={nameOf(p)} sub={p.joined ? answerOf(p.id, props.of ?? []) : INVITED} tile={<Face p={p} name={nameOf(p)} />} checked={props.value.includes(p.id)} onChange={() => props.onTurn(p.id)} />}</For></div>
);
/** Leads to that step. It is only there once somebody else is. */
export const ShareRow = (props: { value: string[]; sub?: string; onClick: () => void }) => <Show when={others().length}><div class="rows"><Row name={t("Share|with people")} sub={props.sub ?? seers(props.value)} tile={<Tile glyph="IconAccounts" />} onClick={() => props.onClick()} /></div></Show>;
/** Offers accounts to somebody, or takes them back once every one is offered. */
export const turnFor = (ids: string[], person: string) => inTurn(async () => {
  const list = state.accounts.filter((a) => ids.includes(a.id));
  const all = list.every((a) => given(a).includes(person));
  const commands = list.filter((a) => given(a).includes(person) === all).map((a) => ({ do: "share", account: a.id, with: turned(given(a), person) }));
  await attempt(confirmed(() => actAll(commands)));
});

const seenBy = (person: string) => state.accounts.filter((a) => a.shared?.includes(person));
function standing(p: Person) {
  if (p.id === state.person.id) return p.name ? t("That's you") : t("Name and picture");
  if (!p.joined) return INVITED;
  const [first, ...more] = seenBy(p.id);
  if (first) return more.length ? t("Sees {account} and {n} more", { account: named(first.name), n: more.length }) : t("Sees {account}", { account: named(first.name) });
  return state.accounts.some((a) => a.asked?.includes(p.id)) ? t("Hasn't answered yet") : t("Sees nothing of yours");
}

export function People() {
  const alone = () => !others().length;
  return (
    <div class="stack gap">
      <Card title={t("People")} hint={alone() ? undefined : t("Everyone has their own accounts. The others only see what that person shares.")} hueIndex={0}>
        <div class="stack">
          <div class="rows"><For each={state.people}>{(p) => <Row name={nameOf(p)} sub={standing(p)} tile={<Face p={p} name={nameOf(p)} />} onClick={() => open({ kind: "person", id: p.id })} />}</For></div>
          <Show when={alone()}><Portrait art="p-herz" /><p class="said center">{t("Who else should use CashCalibur? Everyone gets their own accounts, and you only share what you want to.")}</p></Show>
        </div>
      </Card>
      <Show when={state.person.owner}><Action label={t("Invite someone")} glyph="IconAdd" main wide onClick={() => open({ kind: "invite" })} /></Show>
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
    say(t("Saved."));
  });
  return steps(builder, (loaded): FrameParts => (loaded ? {
    title: t("Build a character"), at: "build", roomy: true, back: () => setBuilder(),
    body: <loaded.Builder recipe={shown().figure} onTake={(figure, photo) => { setPicked({ figure, photo }); setBuilder(); }} />,
  } : {
    title, at: "looks", back,
    foot: saveFoot(t("Save"), () => void save(), () => busy() || !name().trim()),
    body: (
      <div class="stack">
        <span class="portrait"><Face p={shown()} name={name().trim() || nameOf(p())} /></span>
        <Field label={t("Name")} value={name()} onChange={setName} />
        <div class="oneline">
          <Action label={t("Build a character")} glyph="IconPencil" disabled={busy()} onClick={() => void build()} />
          <Action label={t("Photo")} glyph="IconFileImage" disabled={busy()} onClick={() => void choose()} />
          <Show when={portraitOf(shown())}><Action label={t("No picture")} glyph="IconClose" onClick={() => setPicked("none")} /></Show>
        </div>
      </div>
    ),
  }));
}

function Myself(props: { p: Person }) {
  const parts = looks(() => props.p, t("Your profile"), close);
  return <SheetFrame title={parts().title!} at={parts().at} back={parts().back} roomy={parts().roomy} foot={parts().foot}>{parts().body}</SheetFrame>;
}

async function share(message: Message) {
  try {
    await navigator.share(message);
  } catch (e) {
    // Closing the choice of apps ends up here as well.
    if ((e as Error).name !== "AbortError") say(t("Sharing didn't work. Copy the link and send it by hand."));
  }
}
/** The step with a new link, which the user sends on their own. */
function sending(name: string, link: string, back?: () => void): FrameParts {
  const message = invitationFor(name, link);
  const shares = canShare(navigator, message);
  const copy = <Action label={t("Copy the link")} glyph="IconCopy" main={!shares} onClick={() => void toClipboard(link, t("The link is copied."))} />;
  return {
    title: t("Invitation for {name}", { name }), at: "sent", back,
    foot: (
      <>
        <Action label={t("Done")} glyph="IconCheck" onClick={close} />
        <Show when={shares} fallback={<><Action label={t("By email")} glyph="IconMail" onClick={() => { location.href = mailTo(message); }} />{copy}</>}>{copy}<Action label={t("Share the link")} glyph="IconSend" main onClick={() => void share(message)} /></Show>
      </>
    ),
    body: (
      <div class="stack">
        <Portrait art="p-herz" /><p class="said center">{t("Send {name} this link. It sets up their own access.", { name })}</p><p class="note center link">{link}</p>
        <p class="from center">{t("The link is valid for seven days and works only once.")}</p>
        <Show when={goesTo(location.href) === null}><p class="from center">{t("It only opens when {name} is on your Wi-Fi or has a VPN to it.", { name })}</p></Show>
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
    say(t("{name} has been removed.", { name }));
  });
  const parts = steps(step, (at): FrameParts | Accessor<FrameParts> => {
    const name = nameOf(props.p);
    if (typeof at === "object") return sending(name, at.link, start);
    if (at === "looks") return looks(() => props.p, t("Name and picture"), start, start);
    if (at === "drop") return {
      title: t("Remove {name}?", { name }), at,
      back: start,
      body: <div class="stack"><OpenSums id={props.p.id} /><p class="said">{t("All accounts created by {name} are deleted along with their transactions and contracts. Anyone who used them too can no longer see them either.", { name })}</p><p class="said">{t("Accounts that others have shared with {name} stay.", { name })}</p><Show when={state.goals.some((g) => savers(g).includes(props.p.id))}><p class="said">{t("What {name} has set aside for your joint savings goals no longer counts there.", { name })}</p></Show></div>,
      foot: <><Action label={t("Cancel")} glyph="IconClose" onClick={close} /><Action label={t("Remove")} ask={t("Really remove?")} glyph="IconTrash" disabled={busy()} onClick={() => void drop()} /></>,
    };
    return {
      title: name, at,
      body: (
        <div class="stack">
          <Show when={state.person.owner}><div class="rows"><Row name={t("Name and picture")} tile={<Face p={props.p} name={name} />} onClick={() => setStep("looks")} /></div></Show>
          <Show when={mine().length} fallback={<p class="said">{t("You don't have any accounts of your own to share yet.")}</p>}>
            <div class="labelled"><Cap hint={t("An account includes its transactions and contracts. {name} is asked first.", { name })}>{t("Can see these accounts")}</Cap><Sees among={mine()} person={props.p.id} value={mine().filter((a) => given(a).includes(props.p.id)).map((a) => a.id)} onTurn={(id) => void turnFor([id], props.p.id)} /></div>
          </Show>
          <Show when={state.person.owner}>
            <Action label={t("New invitation link")} glyph="IconLink" wide disabled={busy()} onClick={() => void again()} />
            <Action label={t("Remove")} glyph="IconTrash" wide onClick={() => setStep("drop")} />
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
      title: t("Invite someone"), at: "form", hint: t("After that you get a link to pass on yourself."),
      foot: saveFoot(t("Invite"), () => void invite(), () => !name().trim() || (nameless && !own().trim()) || busy(), "IconSend"),
      body: (
        <div class="stack">
          <Field label={t("Name")} hint={t("Who are you inviting?")} value={name()} onChange={setName} />
          <Show when={nameless}><Field label={t("Your name")} hint={t("So people know who you are")} value={own()} onChange={setOwn} /></Show>
          <Show when={mine().length}>
            <div class="labelled"><Cap hint={t("You can change this at any time. Nobody sees your accounts unless you share them.")}>{t("Can see these accounts")}</Cap><Sees among={mine()} value={sees()} onTurn={(id) => setSees(turned(sees(), id))} /></div>
          </Show>
        </div>
      ),
    };
  });
  return <SheetFrame steady title={parts().title!} hint={parts().hint} at={parts().at} foot={parts().foot}>{parts().body}</SheetFrame>;
}

/** Asks whether the user wants to see what somebody would like to show them, one account after the other. */
export function OfferWindow(props: { id: string }) {
  const { busy, run } = useBusy();
  const [id, setId] = createSignal(untrack(() => props.id));
  const offer = createMemo<Offer | undefined>((shown) => state.offers.find((o) => o.account === id()) ?? (busy() ? shown : undefined));
  closeWithout(offer);
  const from = () => { const p = state.people.find((x) => x.id === offer()?.from); return p ? nameOf(p) : t("Someone"); };
  const answer = (agree: boolean) => run(async () => {
    const { account, name } = offer()!;
    if (!(await tell({ do: "answerOffer", account, agree }))) return;
    say(agree ? t("{account} is now among your accounts.", { account: named(name) }) : t("All right, you won't see {account}.", { account: named(name) }));
    if (state.offers.length) setId(state.offers[0].account);
  });
  return (
    <Show when={offer()}>
      {(o) => (
        <SheetFrame title={t("Would you like to see this account?")} at={o().account} foot={<><Action label={t("No")} glyph="IconClose" disabled={busy()} onClick={() => void answer(false)} /><Action label={t("Yes")} glyph="IconCheck" main disabled={busy()} onClick={() => void answer(true)} /></>}>
          <div class="stack">
            <p class="said">{t("{person} would like to show you the account {account}. You then also see the transactions and contracts on it.", { person: from(), account: named(o().name) })}</p>
            <p class="from">{t("{person} is told what you decide.", { person: from() })}</p>
          </div>
        </SheetFrame>
      )}
    </Show>
  );
}
