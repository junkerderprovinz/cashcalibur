import { For, createSignal, onCleanup } from "solid-js";
import { frames } from "./flicker.ts";
import { Seg } from "./ui.tsx";

/** Slow enough for every generator. */
const PAUSE = 50;
/** The blinking bars a TAN generator is held against. Its marks have to meet the outer bars, so the width can be changed. */
export function Flicker(props: { code: string }) {
  const all = frames(props.code);
  const [at, setAt] = createSignal(0);
  const [width, setWidth] = createSignal("220");
  const timer = setInterval(() => setAt((at() + 1) % all.length), PAUSE);
  onCleanup(() => clearInterval(timer));
  return (
    <>
      <div role="img" aria-label="Blinkende Grafik für deinen TAN-Generator" style={{ display: "grid", "grid-template-columns": "repeat(5, 1fr)", gap: "14px", width: `${width()}px`, height: "130px", padding: "12px", "justify-self": "center", background: "black" }}>
        <For each={[0, 1, 2, 3, 4]}>{(i) => <i style={{ background: all[at()][i] ? "white" : "black" }} />}</For>
      </div>
      <Seg label="Breite der Grafik" items={[["160", "Schmal"], ["220", "Mittel"], ["280", "Breit"]]} value={width()} onChange={setWidth} />
    </>
  );
}
