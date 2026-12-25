import { componentText, type AutoBackupSettings } from "@glimstone/core";
import { AutoBackupCard } from "@glimstone/solid";
import { Show, createEffect, createResource, createSignal, on, onCleanup } from "solid-js";
import { useBusy } from "./busy.ts";
import type { Booking } from "./data.ts";
import { Field } from "./fields.tsx";
import { save as saveAs } from "./files.ts";
import { shortDay } from "./format.ts";
import { pickFile } from "./pick-file.ts";
import { sentence } from "./refusals.ts";
import { act, forget, state, sync } from "./state.ts";
import { attempt, close, nameOfBooking, open, say, tell } from "./store.ts";
import { Action, SheetFrame, saveFoot } from "./ui.tsx";
import { ask, load, type Refused } from "./wire.ts";

/** The keys and tokens go along while `carry` is on, which takes a password. */
interface Settings { plan: AutoBackupSettings; carry: boolean }
interface Kept { trouble: string | null; lost: string[]; list: { name: string; at: string }[] }
const words = componentText("de").autoBackupCard;
const UNLOCKED = "Setz unter Einstellungen > Sperre ein Passwort, damit auch die Zugangsdaten mitkommen.";
const FOLDER = ["folder_unusable", "folder_unmapped"];
/** How long somebody pauses who has finished typing. */
const PAUSE = 600;

async function download(path: string, what: string) {
  const got = await attempt(load(path));
  if (!got) return;
  saveAs(got.name, got.file);
  say(`${what} liegt in deinen Downloads.`);
}
/** Puts a backup in place of everything that is here. */
async function restore(file: File, password?: string) {
  const form = new FormData();
  if (password !== undefined) form.append("password", password);
  form.append("file", file);
  const { before } = await ask<{ before: string | null }>("POST", "backups/restore", form);
  forget();
  await sync();
  close();
  say(`Die Sicherung ist eingespielt.${before ? " Was vorher da war, liegt als eigene Sicherung im Sicherungsordner." : ""}`);
}

function withoutReceipt(lost: Booking[]) {
  if (lost.length > 3) return [`${lost.length} Belege lassen sich nicht mehr lesen und fehlen in der Sicherung.`];
  return lost.map((b) => `Der Beleg zu ${nameOfBooking(b)} vom ${shortDay(b.day)} lässt sich nicht mehr lesen und fehlt in der Sicherung.`);
}

export function Backups(props: { hueIndex: number }) {
  const settings = () => state.backups as Settings | undefined;
  return <Show when={settings()}>{(s) => <BackupCard settings={s()} hueIndex={props.hueIndex} />}</Show>;
}
function BackupCard(props: { settings: Settings; hueIndex: number }) {
  const [kept, { refetch }] = createResource(() => [props.settings, state.rev], () => ask<Kept>("GET", "backups").catch(() => undefined));
  const [typed, setTyped] = createSignal<AutoBackupSettings>();
  const [refused, setRefused] = createSignal<string>();
  const saving = useBusy();
  const restoring = useBusy();
  const busy = () => saving.busy() || restoring.busy();
  const choose = async () => {
    const file = await pickFile(".backup");
    if (!file) return;
    await restoring.run(() => restore(file).catch((e: Refused) => (e.code === "backup_locked" ? open({ kind: "unlock", file }) : say(sentence(e.code)))));
  };
  let late = 0;
  const save = () => {
    clearTimeout(late);
    late = 0;
    act({ do: "backups", patch: { plan: typed() } }).then(() => setRefused(), (e: Refused) => (FOLDER.includes(e.code) ? setRefused(e.code) : say(sentence(e.code))));
  };
  const change = (plan: AutoBackupSettings) => { setTyped(plan); clearTimeout(late); late = window.setTimeout(save, PAUSE); };
  // What was typed gives way once the server has it, or another device has set something else.
  createEffect(on(() => props.settings, () => { if (!late) setTyped(); }, { defer: true }));
  onCleanup(() => { if (late) save(); });
  const latest = () => { const at = kept.latest?.list[0]?.at; return at ? new Date(at) : null; };
  const trouble = () => kept.latest?.trouble ?? "";
  const folderError = () => { const code = refused() ?? FOLDER.find((c) => c === trouble()); return code && sentence(code); };
  const failures = () => [
    ...(trouble() && !FOLDER.includes(trouble()) ? [sentence(trouble())] : []),
    ...withoutReceipt(state.bookings.filter((b) => kept.latest?.lost.includes(b.id))),
  ];
  const text = () => ({ ...words, sealed: words.guarded, sealedHint: props.settings.carry ? words.carried : words.leftOut, unlocked: words.open, unlockedHint: UNLOCKED, credentialsUnlocked: UNLOCKED });
  return (
    <AutoBackupCard
      value={typed() ?? props.settings.plan} onChange={change} sealed={state.locked}
      credentials={props.settings.carry} onCredentials={(carry) => void tell({ do: "backups", patch: { carry } })} latest={latest()} stored={kept.latest?.list.length} failures={failures()} folderError={folderError()}
      text={text()} app="CoinRealm" lang="de" folderPlaceholder="/config/backups" hueIndex={props.hueIndex}
    >
      <Action label="Exportieren" glyph="IconExport" disabled={busy()} onClick={() => void saving.run(() => download("backup", "Die Sicherung")).then(() => refetch())} />
      <Action label={restoring.busy() ? "Wird eingespielt" : "Importieren"} ask="Wirklich alles ersetzen?" glyph={restoring.busy() ? "IconSync" : "IconImport"} disabled={busy()} onClick={() => void choose()} />
      <Action label="Als Tabelle speichern" glyph="IconFileSheet" disabled={busy()} onClick={() => void saving.run(() => download("export.csv", "Die Tabelle"))} />
    </AutoBackupCard>
  );
}

export function UnlockWindow(props: { file: File }) {
  const [password, setPassword] = createSignal("");
  const [wrong, setWrong] = createSignal(false);
  const { busy, run } = useBusy();
  const go = () => run(() => attempt(restore(props.file, password()).catch((e: Refused) => { if (e.code !== "wrong_password") throw e; setWrong(true); })));
  return (
    <SheetFrame title="Passwort der Sicherung" foot={saveFoot("Importieren", () => void go(), () => busy() || !password(), "IconImport")}>
      <div class="stack">
        <p class="from">Diese Sicherung ist verschlüsselt. Mit dem Passwort von damals geht sie wieder auf.</p>
        <Field label="Passwort" value={password()} onChange={(v) => { setPassword(v); setWrong(false); }} secret focus />
        <Show when={wrong()}><p class="note warn" role="alert">Das Passwort passt nicht zu dieser Sicherung.</p></Show>
      </div>
    </SheetFrame>
  );
}
