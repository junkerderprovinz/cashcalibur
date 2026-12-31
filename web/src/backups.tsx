import type { AutoBackupSettings } from "@glimstone/core";
import { AutoBackupCard } from "@glimstone/solid";
import { For, Show, createEffect, createResource, createSignal, on, onCleanup } from "solid-js";
import { confirmed } from "./access.ts";
import { useBusy } from "./busy.ts";
import { today } from "./calendar.ts";
import type { Booking } from "./data.ts";
import { Field } from "./fields.tsx";
import { save as saveAs } from "./files.ts";
import { fileSize, relativeDay, shortDay } from "./format.ts";
import { COMPONENTS, language, locale, t } from "./i18n.ts";
import { pickFile } from "./pick-file.ts";
import { sentence } from "./refusals.ts";
import { act, forget, state, sync } from "./state.ts";
import { attempt, close, nameOfBooking, open, say, tell } from "./store.ts";
import { useSure } from "./sure.ts";
import { Action, Row, SheetFrame, Typing, saveFoot } from "./ui.tsx";
import { withoutFactor, type Unguarded } from "./unguarded.ts";
import { ask, load, type Refused } from "./wire.ts";

/** The keys and tokens go along while `carry` is on, which takes a password. */
interface Settings { plan: AutoBackupSettings; carry: boolean }
interface Backup { name: string; at: string; size: number }
interface Kept { trouble: string | null; lost: string[]; list: Backup[] }
const TEXT = { ...COMPONENTS.autoBackupCard, passwordPlace: t("Settings > Lock") };
const FOLDER = ["folder_unusable", "folder_unmapped"];
/** How long somebody pauses who has finished typing. */
const PAUSE = 600;

export async function download(path: string, what: string, method?: "POST") {
  const got = await attempt(load(path, method));
  if (!got) return;
  saveAs(got.name, got.file);
  say(t("{what} is in your downloads.", { what }));
}
function formOf(file: File, password?: string) {
  const form = new FormData();
  if (password !== undefined) form.append("password", password);
  form.append("file", file);
  return form;
}
/** Puts a backup in place of everything that is here. One that the server keeps goes by its name. */
async function restore(from: File | string, password?: string) {
  const [path, body] = typeof from === "string" ? [`backups/${encodeURIComponent(from)}/restore`, { password }] : ["backups/restore", formOf(from, password)];
  const done = await confirmed(() => ask<{ before: string | null; unguarded: Unguarded[] }>("POST", path, body));
  if (!done) return;
  forget();
  await sync();
  close();
  say(`${t("The backup has been restored.")}${done.before ? ` ${t("What was here before is in the backup folder as a backup of its own.")}` : ""}${withoutFactor(done.unguarded)}`);
}

function withoutReceipt(lost: Booking[]) {
  if (lost.length > 3) return [t("{n} receipts can no longer be read and are missing from the backup.", { n: lost.length })];
  return lost.map((b) => t("The receipt for {name} from {day} can no longer be read and is missing from the backup.", { name: nameOfBooking(b), day: shortDay(b.day) }));
}

export function Backups(props: { hueIndex: number }) {
  const settings = () => state.backups as Settings | undefined;
  return <Show when={settings()}>{(s) => <BackupCard settings={s()} hueIndex={props.hueIndex} />}</Show>;
}
function BackupCard(props: { settings: Settings; hueIndex: number }) {
  const [kept, { refetch }] = createResource(() => [props.settings, state.rev], () => ask<Kept>("GET", "backups").catch(() => undefined));
  const [typed, setTyped] = createSignal<AutoBackupSettings>();
  const [refused, setRefused] = createSignal<string>();
  const { busy, run } = useBusy();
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
  return (
    <AutoBackupCard
      value={typed() ?? props.settings.plan} onChange={change} locked={state.locked}
      credentials={props.settings.carry} onCredentials={(carry) => void tell({ do: "backups", patch: { carry } })} latest={latest()} stored={kept.latest?.list.length} failures={failures()} folderError={folderError()}
      text={TEXT} app="CashCalibur" lang={language} folderPlaceholder="/config/backups" hueIndex={props.hueIndex}
    >
      <Action label={t("Export")} glyph="IconExport" disabled={busy()} onClick={() => void run(() => download("backup", t("The backup"), "POST")).then(() => refetch())} />
      <Action label={t("Import")} glyph="IconImport" disabled={busy()} onClick={() => open({ kind: "backups" })} />
      <Action label={t("Save as a spreadsheet")} glyph="IconFileSheet" disabled={busy()} onClick={() => void run(() => download("export.csv", t("The table")))} />
    </AutoBackupCard>
  );
}

const SURE = t("Really replace everything?");
const UNDER_WAY = t("Restoring");
/** The backups on the server and the way to one on this device. */
export function ImportWindow() {
  const [kept, setKept] = createSignal<Kept>();
  const [refused, setRefused] = createSignal<string>();
  const [chosen, setChosen] = createSignal<File | string>();
  const { busy, run } = useBusy();
  ask<Kept>("GET", "backups").then(setKept, (e: Refused) => setRefused(e.code));
  const none = () => { const code = refused() ?? FOLDER.find((c) => c === kept()?.trouble); return code ? sentence(code) : t("There's no backup on the server yet."); };
  const take = (from: File | string) => run(async () => {
    setChosen(from);
    await restore(from).catch((e: Refused) => (e.code === "backup_locked" ? open({ kind: "unlock", from }) : say(sentence(e.code))));
    setChosen();
  });
  const choose = async () => { const file = await pickFile(".backup"); if (file) await take(file); };
  const BackupRow = (props: { backup: Backup }) => {
    const { sure, press } = useSure(() => void take(props.backup.name));
    const at = () => new Date(props.backup.at);
    const time = () => t("{time}", { time: at().toLocaleTimeString(locale, { hour: "2-digit", minute: "2-digit" }) });
    const under = () => (chosen() === props.backup.name ? UNDER_WAY : sure() ? SURE : time());
    return <Row name={relativeDay(at().toLocaleDateString("sv"), today())} sub={under()} ask={sure()} value={fileSize(props.backup.size)} plain onClick={() => { if (!busy()) press(); }} />;
  };
  const byFile = () => chosen() instanceof File;
  return (
    <SheetFrame title={t("Import a backup")} foot={<><Action label={t("Cancel")} glyph="IconClose" onClick={close} /><Action label={byFile() ? UNDER_WAY : t("Choose a file")} ask={SURE} glyph={byFile() ? "IconSync" : "IconUpload"} disabled={busy()} onClick={() => void choose()} /></>}>
      <Show when={kept() || refused()} fallback={<Typing />}>
        <Show when={kept()?.list.length} fallback={<p class="nothing">{none()}</p>}>
          <div class="rows"><For each={kept()!.list}>{(backup) => <BackupRow backup={backup} />}</For></div>
        </Show>
      </Show>
    </SheetFrame>
  );
}

export function UnlockWindow(props: { from: File | string }) {
  const [password, setPassword] = createSignal("");
  const [wrong, setWrong] = createSignal(false);
  const { busy, run } = useBusy();
  const go = () => run(() => attempt(restore(props.from, password()).catch((e: Refused) => { if (e.code !== "wrong_password") throw e; setWrong(true); })));
  return (
    <SheetFrame title={t("Password of the backup")} foot={saveFoot(t("Import"), () => void go(), () => busy() || !password(), "IconImport")}>
      <div class="stack">
        <p class="from">{t("This backup is encrypted. It opens with the password you had back then.")}</p>
        <Field label={t("Password")} value={password()} onChange={(v) => { setPassword(v); setWrong(false); }} secret focus />
        <Show when={wrong()}><p class="note warn" role="alert">{t("The password doesn't match this backup.")}</p></Show>
      </div>
    </SheetFrame>
  );
}
