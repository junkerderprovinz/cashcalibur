import { For, Show, createSignal } from "solid-js";
import { AccentChoice, Card, ColorPicker, ToneChoice } from "@glimstone/solid";
import { RAINBOW, componentText, discoTap, leafTap, stoneTap, stormTap } from "@glimstone/core";
import { Glyph } from "./glyph.tsx";
import { look, setLook, type Look } from "./look.ts";
import { askForMotion } from "./shake.ts";
import { setOnDevice, state } from "./state.ts";
import { open, prefer, say } from "./store.ts";
import { Row, Seg, Switch, Tile } from "./ui.tsx";

const words = componentText("de");
type Choice = [id: string, name: string, glyph?: string];

/** The colours in force at once, so a tap changes one instead of choosing it. */
function Palette(props: { value: string[]; onChange: (next: string[]) => void }) {
  const [at, setAt] = createSignal<number | null>(null);
  const discs: HTMLButtonElement[] = [];
  return (
    <div class="glim-hue-choice palette" role="group" aria-label="Farbpalette">
      <For each={RAINBOW}>{(_, i) => <button ref={(el) => { discs[i()] = el; }} type="button" class="glim-hue-disc" aria-label={`Farbe ${i() + 1} ändern`} title="Ändern" onClick={() => setAt(at() === i() ? null : i())}><span style={{ background: props.value[i()] }} /></button>}</For>
      <Show when={props.value.some((hex, i) => hex !== RAINBOW[i])}><button type="button" class="icon" aria-label="Farbpalette zurücksetzen" title="Zurücksetzen" onClick={() => props.onChange(RAINBOW)}><Glyph name="IconUndo" size={18} /></button></Show>
      <Show when={at() !== null && { place: at()! }} keyed>{({ place }) => <ColorPicker value={props.value[place]} anchor={discs[place]} text={words.colorPicker} names={false} swatches={RAINBOW} onApply={(hex) => props.onChange(props.value.map((x, i) => (i === place ? hex : x)))} onClose={() => setAt(null)} />}</Show>
    </div>
  );
}

export function Looks() {
  const taps = { leaf: { taps: 0 }, stone: { taps: 0 }, storm: { taps: 0 }, disco: { taps: 0, last: 0 } };
  const now = look();
  // What was found by tapping stays on offer as long as the page is open.
  const [found, setFound] = createSignal({ leaf: now.shape === "leaf", stone: now.light === "stone", storm: now.motion === "storm", disco: now.disco });
  const reveal = (what: keyof typeof taps, patch: Partial<Look>) => { setFound({ ...found(), [what]: true }); setLook(patch); };
  const hidden = (what: keyof typeof taps, choice: Choice): Choice[] => (found()[what] ? [choice] : []);
  const row = <K extends keyof Look>(name: string, key: K, items: () => Choice[], after?: (id: string, before: string) => void) => (
    <>
      <h3 class="cap">{name}</h3>
      <Seg label={name} items={items()} value={String(look()[key])} onChange={(id) => { const before = String(look()[key]); setLook({ [key]: id } as Partial<Look>); after?.(id, before); }} />
    </>
  );
  return (
    <div class="stack gap">
      <Card title="Darstellung" hueIndex={3}>
        <div class="stack looks">
          {row("Helligkeit", "theme", () => [["system", "System", "IconThemeSystem"], ["light", "Hell", "IconSun"], ["dark", "Dunkel", "IconMoon"]])}
          <div class="rows"><Switch label="OLED" hint="Macht den Hintergrund im dunklen Design ganz schwarz." checked={look().oled} onChange={(oled) => setLook({ oled })} /></div>
          <div class="rows"><Switch label="Beträge verbergen" hint="Am Handy kannst du dafür auch das Gerät schütteln." checked={state.hide} onChange={(hide) => { setOnDevice({ hide }); void askForMotion(); }} /></div>
          <h3 class="cap">Grundton</h3>
          <ToneChoice label="Grundton" text={{ ...words.hueChoice, ...words.toneChoice, picker: words.colorPicker }} value={look().tone} onChange={(tone) => setLook({ tone })} />
          <Seg label="Stärke des Grundtons" items={[["neutral", "Neutral", "IconToneNeutral"], ["soft", "Dezent", "IconToneSoft"], ["strong", "Kräftig", "IconToneStrong"]]} value={look().strength} onChange={(strength) => setLook({ strength: strength as Look["strength"] })} />
          {row("Farben", "colours", () => [["off", "Eine", "IconColourOne"], ["on", "Bunt", "IconColourMany"], ["reactive", "Bei Berührung", "IconLabelReactive"]], (id) => { if (discoTap(taps.disco, id === "on", { now: performance.now() })) reveal("disco", { disco: true }); })}
          <Show
            when={look().colours === "off"}
            fallback={(
              <>
                <h3 class="cap">Farbpalette</h3>
                <Palette value={look().palette} onChange={(palette) => setLook({ palette })} />
                <div class="rows">
                  <Switch label="Farbenrotation" hint="Jeder Start beginnt mit einer anderen Farbe." checked={look().rotate} onChange={(rotate) => setLook({ rotate })} />
                  <Show when={found().disco}><Switch label="Disco" checked={look().disco} onChange={(disco) => setLook({ disco })} /></Show>
                </div>
              </>
            )}
          >
            <h3 class="cap">Akzentfarbe</h3>
            <AccentChoice label="Akzentfarbe" text={words.accentChoice} value={look().accent} onChange={(accent) => setLook({ accent })} />
          </Show>
          {row("Ecken", "shape", () => [["round", "Rund", "IconCornerRound"], ["soft", "Weich", "IconCornerSoft"], ["square", "Eckig", "IconCornerSquare"], ...hidden("leaf", ["leaf", "Blatt", "IconCornerLeaf"])], (id, before) => { if (leafTap(taps.leaf, id, before)) reveal("leaf", { shape: "leaf" }); })}
          {row("Licht", "light", () => [["off", "Aus", "IconLightOff"], ["edge", "Kante", "IconLightEdge"], ["glow", "Glanz", "IconLightGlow"], ...hidden("stone", ["stone", "Stein", "IconLightStone"])], (id, before) => { if (stoneTap(taps.stone, id, before)) reveal("stone", { light: "stone" }); })}
          {row("Symbole", "glyphs", () => [["filled", "Gefüllt", "IconGlyphsFilled"], ["line", "Linie", "IconGlyphsLine"]])}
          {row("Layout", "layout", () => [["cards", "Mit Karten", "IconLayoutCards"], ["flat", "Ohne Karten", "IconLayoutFlat"]])}
          {row("Zeilenhöhe", "density", () => [["compact", "Eng", "IconRowCompact"], ["normal", "Normal", "IconRowMedium"], ["airy", "Luftig", "IconRowComfortable"]])}
          {row("Beschriftung der Knöpfe", "labels", () => [["text", "Text", "IconLabelText"], ["textGlyph", "Beides", "IconLabelTextGlyph"], ["glyph", "Symbol", "IconLabelGlyph"]])}
          {row("Animationen", "motion", () => [["off", "Aus", "IconMotionOff"], ["subtle", "Dezent", "IconMotionSubtle"], ["wild", "Wild", "IconMotionWild"], ...hidden("storm", ["storm", "Sturm", "IconMotionStorm"])], (id, before) => { if (stormTap(taps.storm, id, before)) reveal("storm", { motion: "storm" }); })}
        </div>
      </Card>
      <Card title="Anordnung" hueIndex={4}>
        <div class="rows">
          <Row name="Karten der Übersicht" tile={<Tile art="h-spielkarten" />} onClick={() => open({ kind: "cards" })} />
          <Show when={state.settings.length}><Row name={words.settingsNav.resetOrder} tile={<Tile art="tausch" />} plain onClick={() => prefer({ settings: [] })} /></Show>
          <Show when={state.seen.length}><Row name={words.notice.restore} tile={<Tile art="z-megafon" />} plain onClick={async () => { if (await prefer({ seen: [] })) say("Die Hinweise deiner KI stehen wieder auf der Übersicht."); }} /></Show>
        </div>
      </Card>
    </div>
  );
}
