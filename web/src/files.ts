import { say } from "./store.ts";

export function saveFile(name: string, type: string, text: string) {
  const link = Object.assign(document.createElement("a"), { href: URL.createObjectURL(new Blob([text], { type })), download: name });
  link.click();
  setTimeout(() => URL.revokeObjectURL(link.href), 1000);
  say(`${name} liegt in deinen Downloads.`);
}
export async function toClipboard(text: string, done: string) {
  try {
    await navigator.clipboard.writeText(text);
    say(done);
  } catch {
    say("Das Kopieren hat nicht geklappt. Markier den Text und kopier ihn von Hand.");
  }
}
