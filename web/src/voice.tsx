import { For, createSignal, onCleanup } from "solid-js";
import { Glyph } from "./glyph.tsx";
import { locale, t } from "./i18n.ts";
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
  "no-speech": t("I didn't hear anything."),
  "audio-capture": t("I can't find a microphone."),
  "not-allowed": t("The browser isn't allowed to use the microphone."),
  "service-not-allowed": t("The browser doesn't allow dictation."),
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
    now.lang = locale;
    now.interimResults = true;
    now.onresult = (e) => setHeard(Array.from(e.results, (r) => r[0].transcript).join(""));
    let trouble = "no-speech";
    now.onerror = (e) => { trouble = e.error; };
    now.onend = () => {
      if (ear !== now) return;
      const text = heard()?.trim();
      stop();
      if (text) onDone(text);
      else if (trouble !== "aborted") say(TROUBLE[trouble] ?? t("Your browser's speech recognition isn't answering right now."));
    };
    setHeard("");
    now.start();
  };
  return { heard, start, stop };
}
export const Hearing = (props: { heard: string; onStop: () => void }) => (
  <div class="field hearing">
    <span class="waves" aria-hidden="true"><For each={[0, 1, 2, 3, 4]}>{(i) => <i style={{ "--i": i }} />}</For></span>
    <span role="status">{props.heard || t("I'm listening")}</span>
    <button type="button" class="icon" aria-label={t("Stop")} title={t("Stop")} onClick={() => props.onStop()}><Glyph name="IconClose" size={18} /></button>
  </div>
);
