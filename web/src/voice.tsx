import { For, createSignal, onCleanup } from "solid-js";
import { Glyph } from "./glyph.tsx";
import { say } from "./store.ts";

interface Recognition extends EventTarget {
  lang: string; interimResults: boolean;
  onresult: ((e: { results: ArrayLike<ArrayLike<{ transcript: string }>> }) => void) | null;
  onerror: ((e: { error: string }) => void) | null;
  onend: (() => void) | null;
  start(): void; abort(): void;
}
const Engine = (window as { SpeechRecognition?: new () => Recognition; webkitSpeechRecognition?: new () => Recognition }).SpeechRecognition ?? (window as { webkitSpeechRecognition?: new () => Recognition }).webkitSpeechRecognition;
/** Not every browser listens. Where it does not, nothing offers it. */
export const hears = !!Engine;
const TROUBLE: Record<string, string> = {
  "no-speech": "Ich habe nichts gehört.",
  "audio-capture": "Ich finde kein Mikrofon.",
  "not-allowed": "Der Browser darf das Mikrofon nicht benutzen.",
  "service-not-allowed": "Der Browser lässt das Diktieren nicht zu.",
};

/** `heard` is what was understood so far, or null while nobody speaks. */
export function useVoice(onDone: (text: string) => void) {
  const [heard, setHeard] = createSignal<string | null>(null);
  let ear: Recognition | null = null;
  const stop = () => { const was = ear; ear = null; was?.abort(); setHeard(null); };
  onCleanup(stop);
  const start = () => {
    stop();
    const now = (ear = new Engine!());
    now.lang = "de-DE";
    now.interimResults = true;
    now.onresult = (e) => setHeard(Array.from(e.results, (r) => r[0].transcript).join(""));
    let trouble = "no-speech";
    now.onerror = (e) => { trouble = e.error; };
    now.onend = () => {
      if (ear !== now) return;
      const text = heard()?.trim();
      stop();
      if (text) onDone(text);
      else if (trouble !== "aborted") say(TROUBLE[trouble] ?? "Die Spracherkennung deines Browsers antwortet gerade nicht.");
    };
    setHeard("");
    now.start();
  };
  return { heard, start, stop };
}
export const Hearing = (props: { heard: string; onStop: () => void }) => (
  <div class="field hearing">
    <span class="waves" aria-hidden="true"><For each={[0, 1, 2, 3, 4]}>{(i) => <i style={{ "--i": i }} />}</For></span>
    <span role="status">{props.heard || "Ich höre zu"}</span>
    <button type="button" class="icon" aria-label="Aufhören" title="Aufhören" onClick={() => props.onStop()}><Glyph name="IconClose" size={18} /></button>
  </div>
);
