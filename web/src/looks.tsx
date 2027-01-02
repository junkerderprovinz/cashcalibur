import { For, Show, createMemo, createSignal } from "solid-js";
import { AccentChoice, Card, ColorPicker, FieldRow, FieldRowGroup, SignInSceneChoice, ToneChoice } from "@glimstone/solid";
import { RAINBOW, discoTap, leafTap, stoneTap, stormTap } from "@glimstone/core";
import { Glyph } from "./glyph.tsx";
import { COMPONENTS, t } from "./i18n.ts";
import { signInMark } from "./logo.tsx";
import { look, setLook, type Look } from "./look.ts";
import { askForMotion } from "./shake.ts";
import { setOnDevice, state } from "./state.ts";
import { open, prefer, say } from "./store.ts";
import { Row, Seg, Switch, Tile } from "./ui.tsx";

type Choice = [id: string, name: string, glyph?: string];

/** The colours in force at once, so a tap changes one instead of choosing it. */
function Palette(props: { value: string[]; onChange: (next: string[]) => void }) {
  const [at, setAt] = createSignal<number | null>(null);
  const discs: HTMLButtonElement[] = [];
  return (
    <div class="glim-hue-choice palette" role="group" aria-label={t("Colour palette")}>
      <For each={RAINBOW}>{(_, i) => <button ref={(el) => { discs[i()] = el; }} type="button" class="glim-hue-disc" aria-label={t("Change colour {n}", { n: i() + 1 })} title={t("Change")} onClick={() => setAt(at() === i() ? null : i())}><span style={{ background: props.value[i()] }} /></button>}</For>
      <Show when={props.value.some((hex, i) => hex !== RAINBOW[i])}><button type="button" class="icon" aria-label={t("Reset the colour palette")} title={t("Reset")} onClick={() => props.onChange(RAINBOW)}><Glyph name="IconUndo" size={18} /></button></Show>
      <Show when={at() !== null && { place: at()! }} keyed>{({ place }) => <ColorPicker value={props.value[place]} anchor={discs[place]} text={COMPONENTS.colorPicker} names={false} swatches={RAINBOW} onApply={(hex) => props.onChange(props.value.map((x, i) => (i === place ? hex : x)))} onClose={() => setAt(null)} />}</Show>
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
    <FieldRow label={name}>
      <Seg label={name} items={items()} value={String(look()[key])} onChange={(id) => { const before = String(look()[key]); setLook({ [key]: id } as Partial<Look>); after?.(id, before); }} />
    </FieldRow>
  );
  const mark = createMemo(() => signInMark(look().accent));
  return (
    <div class="stack gap">
      <Card title={t("Appearance")} hueIndex={3}>
        <FieldRowGroup class="looks">
          {row(t("Brightness"), "theme", () => [["system", t("System"), "IconThemeSystem"], ["light", t("Light"), "IconSun"], ["dark", t("Dark"), "IconMoon"]])}
          <div class="rows"><Switch label="OLED" hint={t("Makes the background of the dark design completely black.")} checked={look().oled} onChange={(oled) => setLook({ oled })} /></div>
          <div class="rows"><Switch label={t("Hide amounts")} hint={t("On a phone you can also shake the device to do this.")} checked={state.hide} onChange={(hide) => { setOnDevice({ hide }); void askForMotion(); }} /></div>
          <FieldRow label={t("Base tone")}>
            <ToneChoice label={t("Base tone")} text={{ ...COMPONENTS.hueChoice, ...COMPONENTS.toneChoice, picker: COMPONENTS.colorPicker }} value={look().tone} onChange={(tone) => setLook({ tone })} />
          </FieldRow>
          <FieldRow label={t("Strength of the base tone")}>
            <Seg label={t("Strength of the base tone")} items={[["neutral", t("Neutral"), "IconToneNeutral"], ["soft", t("Subtle"), "IconToneSoft"], ["strong", t("Strong"), "IconToneStrong"]]} value={look().strength} onChange={(strength) => setLook({ strength: strength as Look["strength"] })} />
          </FieldRow>
          {row(t("Colours"), "colours", () => [["off", t("One"), "IconColourOne"], ["on", t("Colourful"), "IconColourMany"], ["reactive", t("On touch"), "IconLabelReactive"]], (id) => { if (discoTap(taps.disco, id === "on", { now: performance.now() })) reveal("disco", { disco: true }); })}
          <Show
            when={look().colours === "off"}
            fallback={(
              <>
                <FieldRow label={t("Colour palette")}><Palette value={look().palette} onChange={(palette) => setLook({ palette })} /></FieldRow>
                <div class="rows">
                  <Switch label={t("Colour rotation")} hint={t("Every start begins with a different colour.")} checked={look().rotate} onChange={(rotate) => setLook({ rotate })} />
                  <Show when={found().disco}><Switch label={t("Disco")} checked={look().disco} onChange={(disco) => setLook({ disco })} /></Show>
                </div>
              </>
            )}
          >
            <FieldRow label={t("Accent colour")}>
              <AccentChoice label={t("Accent colour")} text={COMPONENTS.accentChoice} value={look().accent} onChange={(accent) => setLook({ accent })} />
            </FieldRow>
          </Show>
          {row(t("Corners"), "shape", () => [["round", t("Round"), "IconCornerRound"], ["soft", t("Soft"), "IconCornerSoft"], ["square", t("Square"), "IconCornerSquare"], ...hidden("leaf", ["leaf", t("Leaf"), "IconCornerLeaf"])], (id, before) => { if (leafTap(taps.leaf, id, before)) reveal("leaf", { shape: "leaf" }); })}
          {row(t("Lighting"), "light", () => [["off", t("Off"), "IconLightOff"], ["edge", t("Edge"), "IconLightEdge"], ["glow", t("Glow"), "IconLightGlow"], ...hidden("stone", ["stone", t("Stone"), "IconLightStone"])], (id, before) => { if (stoneTap(taps.stone, id, before)) reveal("stone", { light: "stone" }); })}
          {row(t("Icons"), "glyphs", () => [["filled", t("Filled"), "IconGlyphsFilled"], ["line", t("Line"), "IconGlyphsLine"]])}
          {row(t("Layout"), "layout", () => [["cards", t("With cards"), "IconLayoutCards"], ["flat", t("Without cards"), "IconLayoutFlat"]])}
          {row(t("Row height"), "density", () => [["compact", t("Tight"), "IconRowCompact"], ["normal", t("Normal"), "IconRowMedium"], ["airy", t("Airy"), "IconRowComfortable"]])}
          {row(t("Button labels"), "labels", () => [["text", t("Text"), "IconLabelText"], ["textGlyph", t("Both"), "IconLabelTextGlyph"], ["glyph", t("Icon"), "IconLabelGlyph"]])}
          {row(t("Animations"), "motion", () => [["off", t("Off"), "IconMotionOff"], ["subtle", t("Subtle"), "IconMotionSubtle"], ["wild", t("Wild"), "IconMotionWild"], ...hidden("storm", ["storm", t("Storm"), "IconMotionStorm"])], (id, before) => { if (stormTap(taps.storm, id, before)) reveal("storm", { motion: "storm" }); })}
          <FieldRow label={COMPONENTS.signInScene.label}>
            <SignInSceneChoice text={COMPONENTS.signInScene} mark={mark()} value={look().signIn} onChange={(signIn) => setLook({ signIn })} />
          </FieldRow>
        </FieldRowGroup>
      </Card>
      <Card title={t("Arrangement")} hueIndex={4}>
        <div class="rows">
          <Row name={t("Cards on the overview")} tile={<Tile art="h-spielkarten" />} onClick={() => open({ kind: "cards" })} />
          <Show when={state.settings.length}><Row name={COMPONENTS.settingsNav.resetOrder} tile={<Tile art="tausch" />} plain onClick={() => prefer({ settings: [] })} /></Show>
          <Show when={state.seen.length}><Row name={COMPONENTS.notice.restore} tile={<Tile art="z-megafon" />} plain onClick={async () => { if (await prefer({ seen: [] })) say(t("The hints from your AI are back on the overview.")); }} /></Show>
        </div>
      </Card>
    </div>
  );
}
