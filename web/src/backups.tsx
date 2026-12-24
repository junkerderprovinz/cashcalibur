import { componentText, type AutoBackupSettings } from "@glimstone/core";
import { AutoBackupCard } from "@glimstone/solid";
import { Show, createEffect, createResource, createSignal, on, onCleanup } from "solid-js";
import { useBusy } from "./busy.ts";
import { Field } from "./fields.tsx";
import { pickFile } from "./pick-file.ts";
import { sentence } from "./refusals.ts";
import { act, forget, state, sync } from "./state.ts";
import { attempt, close, open, say, tell } from "./store.ts";
import { Action, SheetFrame, saveFoot } from "./ui.tsx";
import { ask, type Refused } from "./wire.ts";

/** The keys and tokens go along while `carry` is on, which takes a password. */
interface Settings { plan: AutoBackupSettings; carry: boolean }
interface Kept { trouble: string | null; list: { name: string; at: string }[] }
const words = componentText("de").autoBackupCard;
const UNLOCKED = "Setz unter Einstellungen > Sperre ein Passwort, damit auch die Zugangsdaten mitkommen.";
/** How long somebody pauses who has finished typing. */
const PAUSE = 600;

function download(path: string, what: string) {
  Object.assign(document.createElement("a"), { href: `/api/${path}`, download: "" }).click();
  say(`${what} landet in deinen Downloads.`);
}
/** Puts a backup in place of everything that is here. */
async function restore(file: File, password?: string) {
  const form = new FormData();
  if (password !== undefined) form.append("password", password);
  form.append("file", file);
  await ask("POST", "backups/restore", form);
  forget();
  await sync();
  close();
  say("Die Sicherung ist eingespielt.");
}
async function choose() {
  const file = await pickFile(".backup");
  if (!file) return;
  await restore(file).catch((e: Refused) => (e.code === "backup_locked" ? open({ kind: "unlock", file }) : say(sentence(e.code))));
}

export function Backups(props: { hueIndex: number }) {
  const settings = () => state.backups as Settings | undefined;
  return <Show when={settings()}>{(s) => <BackupCard settings={s()} hueIndex={props.hueIndex} />}</Show>;
}
function BackupCard(props: { settings: Settings; hueIndex: number }) {
  const [kept] = createResource(() => props.settings, () => ask<Kept>("GET", "backups").catch(() => undefined));
  const [typed, setTyped] = createSignal<AutoBackupSettings>();
  const [refused, setRefused] = createSignal<string>();
  let late = 0;
  const save = () => {
    clearTimeout(late);
    late = 0;
    act({ do: "backups", patch: { plan: typed() } }).then(() => setRefused(), (e: Refused) => (e.code === "folder_unusable" ? setRefused(e.code) : say(sentence(e.code))));
  };
  const change = (plan: AutoBackupSettings) => { setTyped(plan); clearTimeout(late); late = window.setTimeout(save, PAUSE); };
  // What was typed gives way once the server has it, or another device has set something else.
  createEffect(on(() => props.settings, () => { if (!late) setTyped(); }, { defer: true }));
  onCleanup(() => { if (late) save(); });
  const latest = () => { const at = kept.latest?.list[0]?.at; return at ? new Date(at) : null; };
  const trouble = () => kept.latest?.trouble;
  const folderError = () => { const code = refused() ?? (trouble() === "folder_unusable" ? "folder_unusable" : undefined); return code && sentence(code); };
  const failures = () => { const code = trouble(); return code && code !== "folder_unusable" ? [sentence(code)] : []; };
  const text = () => ({ ...words, sealed: words.guarded, sealedHint: props.settings.carry ? words.carried : words.leftOut, unlocked: words.open, unlockedHint: UNLOCKED, credentialsUnlocked: UNLOCKED });
  return (
    <AutoBackupCard
      value={typed() ?? props.settings.plan} onChange={change} sealed={state.locked}
      credentials={props.settings.carry} onCredentials={(carry) => void tell({ do: "backups", patch: { carry } })} latest={latest()} stored={kept.latest?.list.length} failures={failures()} folderError={folderError()}
      text={text()} app="CoinTriumph" lang="de" folderPlaceholder="/config/backups" hueIndex={props.hueIndex}
    >
      <Action label="Exportieren" glyph="IconExport" onClick={() => download("backup", "Die Sicherung")} />
      <Action label="Importieren" glyph="IconImport" onClick={() => void choose()} />
      <Action label="Als Tabelle speichern" glyph="IconFileSheet" onClick={() => download("export.csv", "Die Tabelle")} />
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
