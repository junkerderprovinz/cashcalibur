import { glyphArt } from "@glimstone/core";
import glyphs from "@glimstone/core/glyphs.json";
import lines from "@glimstone/core/glyphs-line.json";
import { setGlyphResolver } from "@glimstone/solid";
import { Show, createMemo } from "solid-js";
import extra from "./extra-glyphs.json";
import extraLines from "./extra-lines.json";

type Entry = { name: string; viewBox: string; svg: string };
const byName = new Map<string, Entry>([...(glyphs as Entry[]), ...extra].map((g) => [g.name, g]));
const lineByName = new Map([...lines, ...extraLines].map((l) => [l.name, l]));

export function Glyph(props: { name: string; size?: number }) {
  const art = createMemo(() => { const g = byName.get(props.name); return g && glyphArt(g, lineByName.get(props.name)); });
  return <Show when={art()}>{(a) => <svg width={props.size ?? 16} height={props.size ?? 16} viewBox={a().viewBox} aria-hidden="true" fill="currentColor" innerHTML={a().svg} />}</Show>;
}

const KEYS: Record<string, string> = {
  save: "IconSave", cancel: "IconClose", close: "IconClose", add: "IconAdd", next: "IconForward", back: "IconBack", bank: "IconLink", file: "IconUpload", done: "IconCheck", unlock: "IconUnlock",
  signIn: "IconSignIn", signOut: "IconSignOut", forgotPassword: "IconHelp", setPassword: "IconKey", removePassword: "IconKeyRevoke", passkey: "IconPasskey", twoFactor: "IconShieldOn", turnOff: "IconShieldOff",
  edit: "IconPencil", delete: "IconTrash", retry: "IconRetry", copy: "IconCopy", download: "IconDownload", confirm: "IconConfirm", deviceLaptop: "IconLaptop", devicePhone: "IconPhone",
};
setGlyphResolver((key) => (KEYS[key] ? <Glyph name={KEYS[key]} /> : undefined));
