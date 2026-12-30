import { t } from "./i18n.ts";
import { say } from "./store.ts";

export function save(name: string, file: Blob) {
  const link = Object.assign(document.createElement("a"), { href: URL.createObjectURL(file), download: name });
  link.click();
  setTimeout(() => URL.revokeObjectURL(link.href), 1000);
}
export function saveFile(name: string, type: string, text: string) {
  save(name, new Blob([text], { type }));
  say(t("{what} is in your downloads.", { what: name }));
}
export async function toClipboard(text: string, done: string) {
  const copied = navigator.clipboard ? await navigator.clipboard.writeText(text).then(() => true, () => false) : byHand(text);
  say(copied ? done : t("Copying didn't work. Select the text and copy it by hand."));
}
/** Browsers keep the clipboard away from an address without https, but still copy what is marked. */
function byHand(text: string) {
  const before = document.activeElement as HTMLElement | null;
  const box = Object.assign(document.createElement("textarea"), { value: text, readOnly: true });
  box.style.cssText = "position:fixed;opacity:0";
  document.body.append(box);
  box.select();
  const copied = document.execCommand("copy");
  box.remove();
  before?.focus({ preventScroll: true });
  return copied;
}
