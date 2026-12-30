import { For, Show, createEffect, createMemo, createSignal, on, onCleanup, onMount, type JSX } from "solid-js";
import "./builder.css";
import { useBusy } from "./busy.ts";
import { drag } from "./drag.ts";
import { SIZE, SMALL, type Cut, type Group, type Look, type Recipe } from "./figure.ts";
import glyphs from "./figure-glyphs.json";
import { figure } from "./figure-heads.ts";
import lines from "./figure-lines.json";
import { studio } from "./figure-studio.ts";
import { Glyph, addGlyphs } from "./glyph.tsx";
import { t } from "./i18n.ts";
import { lookHistory } from "./look-history.ts";
import { still } from "./motion.ts";
import { sentence } from "./refusals.ts";
import { say } from "./store.ts";
import { Action } from "./ui.tsx";

addGlyphs(glyphs, lines);
const GLYPHS: Record<string, string> = { head: "FigureHead", skin: "IconTabLook", hair: "FigureHair", eyes: "IconEye", brows: "FigureBrows", mouth: "FigureMouth", face: "FigureFace", beard: "FigureBeard", glasses: "FigureGlasses", hat: "FigureHat", jewellery: "FigureJewellery", top: "FigureTop" };
const WHOLE: Cut = [0, 0, 1];
/** The side of the picture that is kept. */
const KEPT = 512;

interface Easel { canvas: HTMLCanvasElement; painted: string }
interface TileEasel extends Easel { group: string; value: string; page: () => number }

const smooth = (): ScrollBehavior => (still() ? "instant" : "smooth");
const isLight = (hex: string) => { const [r, g, b] = [1, 3, 5].map((i) => parseInt(hex.slice(i, i + 2), 16)); return 0.299 * r + 0.587 * g + 0.114 * b > 140; };

/** Brings the chosen one into its own scroller and moves nothing around it. */
function reveal(button: Element, behavior = smooth()) {
  const box = button.closest(".swatches, .shelf")!, a = button.getBoundingClientRect(), b = box.getBoundingClientRect();
  if (box.matches(".swatches")) { if (a.left < b.left + 44 || a.right > b.right - 44) box.scrollBy({ left: a.left + a.width / 2 - b.left - b.width / 2, behavior }); }
  else if (a.top < b.top || a.bottom > b.bottom) box.scrollBy({ top: a.top < b.top ? a.top - b.top - 8 : a.bottom - b.bottom + 12, behavior });
}

/** A choice of which the arrow keys pick the neighbour, in every direction there is one. */
function Choice(props: { label: string; class: string; values: string[]; value: string; name: (value: string) => string; item: string; pulled?: boolean; style?: (value: string) => JSX.CSSProperties | undefined; onPick: (value: string) => void; children: (value: string) => JSX.Element }) {
  let box!: HTMLDivElement;
  if (props.pulled) drag(() => box, "x");
  const key = (e: KeyboardEvent) => {
    const columns = getComputedStyle(box).gridTemplateColumns.split(" ").length, i = props.values.indexOf(props.value);
    const to = { ArrowRight: i + 1, ArrowLeft: i - 1, ArrowDown: i + columns, ArrowUp: i - columns, Home: 0, End: props.values.length - 1 }[e.key];
    if (to === undefined) return;
    e.preventDefault();
    if (!(to in props.values)) return;
    props.onPick(props.values[to]);
    (box.children[to] as HTMLElement).focus({ preventScroll: true });
    reveal(box.children[to]);
  };
  return (
    <div ref={box} class={props.class} role="radiogroup" aria-label={props.label} tabIndex={-1} onKeyDown={key}>
      <For each={props.values}>
        {(value) => (
          <button type="button" role="radio" class={props.item} style={props.style?.(value)} aria-label={props.name(value)} title={props.name(value)} aria-checked={value === props.value} tabIndex={value === props.value ? 0 : -1} onClick={() => props.onPick(value)}>
            {props.children(value)}
          </button>
        )}
      </For>
    </div>
  );
}

/** Puts a person together out of drawn parts. `onTake` gets the parts and the finished picture as a data URL. */
export function Builder(props: { recipe?: Recipe; onTake: (recipe: Recipe, picture: string) => void }) {
  const { look, set, roll, undo, canUndo } = lookHistory(figure, props.recipe);
  const { busy, run } = useBusy();
  const kinds = createMemo(() => figure.kinds(look()));
  const [open, setOpen] = createSignal(kinds()[0].id);
  /** Where the open kind stands. Not every head has every kind, so it may have gone. */
  const at = createMemo(() => Math.max(0, kinds().findIndex((k) => k.id === open())));
  const [said, setSaid] = createSignal("");
  // Listed by name, so switching the head keeps every tab and tile that both heads have.
  const ids = createMemo(() => kinds().map((k) => k.id)), kindOf = (id: string) => kinds().find((k) => k.id === id)!;
  let root!: HTMLDivElement, row!: HTMLDivElement, strip!: HTMLDivElement, dice!: HTMLButtonElement;
  drag(() => row, "x");
  const stage = { painted: "" } as Easel;
  const tiles = new Set<TileEasel>();
  /** What could not be drawn, to be tried again once there is a connection. */
  const missed = new Set<Easel>();

  const mark = (l: Look, width: number) => `${figure.appearance(l)}|${width}`;
  const maker = studio((busy) => {
    const density = Math.min(devicePixelRatio, 3), width = Math.min(SIZE, Math.round(stage.canvas.clientWidth * density));
    if (width && stage.painted !== mark(look(), width) && !busy(stage)) {
      // A new figure comes from the small pictures first and turns sharp a moment later.
      const coarse = Math.min(width, SMALL);
      return { for: stage, look: look(), cut: WHOLE, width: stage.painted === mark(look(), coarse) ? width : coarse };
    }
    let best, rank = 3;
    for (const tile of tiles) {
      const away = Math.abs(tile.page() - at());
      if (away > 1 || busy(tile)) continue;
      const button = tile.canvas.parentElement!, shelf = button.closest(".shelf")!, room = shelf.clientHeight, y = button.offsetTop - shelf.scrollTop;
      const hidden = y + button.offsetHeight < 0 || y > room, r = away ? 2 : hidden ? 1 : 0;
      if (r >= rank || (hidden && (away || y > 2 * room || y < -room))) continue;
      const side = Math.round(button.clientWidth * density), shown = figure.change(look(), tile.group, tile.value);
      if (!side || tile.painted === mark(shown, side)) continue;
      best = { for: tile, look: shown, cut: figure.cutOf(shown, tile.group), width: side };
      rank = r;
      if (!r) break;
    }
    return best;
  }, (wish, picture) => {
    const easel = wish.for as Easel;
    easel.painted = mark(wish.look, wish.width);
    if (!picture) {
      if (!missed.size) say(sentence("offline"));
      missed.add(easel);
      return;
    }
    if (easel.canvas.width !== picture.width) easel.canvas.width = easel.canvas.height = picture.width;
    easel.canvas.getContext("bitmaprenderer")!.transferFromImageBitmap(picture);
  });
  createEffect(() => { look(); at(); maker.plan(); });
  const again = () => { for (const easel of missed) easel.painted = ""; missed.clear(); maker.plan(); };

  // The strip scrolls by itself and the row of categories follows it.
  let heading = -1;
  const place = (i: number) => i * strip.getBoundingClientRect().width;
  const arrive = (i: number) => {
    setOpen(kinds()[i].id);
    const tab = row.children[i] as HTMLElement;
    row.scrollTo({ left: tab.offsetLeft - row.offsetLeft - (row.clientWidth - tab.offsetWidth) / 2, behavior: smooth() });
  };
  const go = (i: number) => {
    const behavior = Math.abs(i - at()) === 1 ? smooth() : "instant";
    heading = behavior === "smooth" ? i : -1;
    arrive(i);
    strip.scrollTo({ left: place(i), behavior });
  };
  const scrolled = () => {
    const i = Math.round(strip.scrollLeft / strip.clientWidth);
    if (heading >= 0) { if (i !== heading) return; heading = -1; }
    if (i !== at() && i in kinds()) arrive(i);
  };
  const settled = () => { if (heading >= 0) { heading = -1; strip.scrollTo({ left: place(at()), behavior: "instant" }); } };
  const turn = (e: KeyboardEvent) => {
    const to = { ArrowRight: at() + 1, ArrowLeft: at() - 1, Home: 0, End: kinds().length - 1 }[e.key];
    if (to === undefined || !(to in kinds())) return;
    e.preventDefault();
    go(to);
    (row.children[to] as HTMLElement).focus({ preventScroll: true });
  };

  const revealAll = (behavior?: ScrollBehavior, within = "") => root.querySelectorAll(`${within}[role=radio][aria-checked=true]`).forEach((b) => reveal(b, behavior));
  /** For the shelves out of sight. The open one stays where the user has it. */
  const revealHidden = () => revealAll("instant", ".kind[inert] ");
  createEffect(on(kinds, () => {
    heading = -1;
    strip.scrollTo({ left: place(at()), behavior: "instant" });
    arrive(at());
    revealHidden();
  }, { defer: true }));
  const step = (change: () => void) => { change(); revealAll(); setSaid(figure.describe(look())); };
  const back = () => { step(undo); if (!canUndo()) dice.focus({ preventScroll: true }); };
  const throwDice = () => {
    step(roll);
    if (!still()) dice.firstElementChild!.animate([{ transform: "none" }, { transform: "rotate(200deg) scale(0.8)", offset: 0.5 }, { transform: "rotate(360deg)" }], { duration: 450, easing: "ease-out" });
  };
  const take = () => run(async () => {
    const taken = look(), picture = await maker.keep(taken, KEPT);
    if (picture) props.onTake(figure.recipe(taken), picture); else say(sentence("offline"));
  });

  onMount(() => {
    let first = true;
    const sized = new ResizeObserver(() => {
      strip.scrollTo({ left: place(at()), behavior: "instant" });
      if (first) revealHidden();
      first = false;
      maker.plan();
    });
    sized.observe(strip);
    addEventListener("online", again);
    onCleanup(() => { sized.disconnect(); removeEventListener("online", again); maker.close(); });
  });

  return (
    <div ref={root} class="builder">
      <section class="stage" aria-label={t("Your character")}>
        <canvas ref={stage.canvas} width={SIZE} height={SIZE} role="img" aria-label={t("Your character")} />
      </section>
      <section class="wardrobe" aria-label={t("Parts")}>
        <div ref={row} class="kinds" role="tablist" aria-label={t("Categories")} tabIndex={-1} onKeyDown={turn} onWheel={(e) => { if (!e.deltaX) row.scrollLeft += e.deltaY; }}>
          <For each={ids()}>
            {(id, i) => <button type="button" role="tab" id={`kind-${id}`} aria-controls={`page-${id}`} aria-selected={i() === at()} tabIndex={i() === at() ? 0 : -1} onClick={() => go(i())}><Glyph name={GLYPHS[id]} size={20} /><span>{kindOf(id).word}</span></button>}
          </For>
        </div>
        {/* Firefox puts everything that scrolls into the tab order. The buttons inside are there already. */}
        <div ref={strip} class="strip" tabIndex={-1} onScroll={scrolled} on:scrollend={settled} onPointerDown={() => { heading = -1; }}>
          <For each={ids()}>
            {(id, i) => (
              <div class="kind" role="tabpanel" id={`page-${id}`} aria-labelledby={`kind-${id}`} inert={i() !== at()}>
                <Show when={kindOf(id).colour}>{(c) => <Swatches group={kindOf(id)} colour={c()} look={look()} onPick={(v) => set(c().key, v)} />}</Show>
                <div class="shelf" tabIndex={-1} onScroll={maker.plan}>
                  <Choice label={kindOf(id).title} class="partgrid" item="part" values={kindOf(id).values} value={look().parts[id]} name={(v) => figure.nameOf(look(), kindOf(id), v)} onPick={(v) => set(id, v)}>
                    {(value) => <canvas ref={(canvas) => { const tile = { canvas, group: id, value, page: i, painted: "" }; tiles.add(tile); onCleanup(() => tiles.delete(tile)); }} width={1} height={1} />}
                  </Choice>
                </div>
              </div>
            )}
          </For>
        </div>
      </section>
      <div class="finish">
        <div class="tries">
          <button type="button" class="btn" disabled={!canUndo()} aria-label={t("Back to the previous look")} title={t("Back to the previous look")} onClick={back}><Glyph name="IconUndo" size={16} /><span class="lb">{t("Back")}</span></button>
          <button ref={dice} type="button" class="btn" title={t("Roll the dice")} onClick={throwDice}><Glyph name="FigureDice" size={16} /><span class="lb">{t("Roll the dice")}</span></button>
        </div>
        <Action label={t("Apply")} glyph="IconApply" main disabled={busy()} onClick={() => void take()} />
      </div>
      <div class="unseen" role="status">{said()}</div>
    </div>
  );
}

/** The colours of a part. A beard may take the one of the hair. */
function Swatches(props: { group: Group; colour: NonNullable<Group["colour"]>; look: Look; onPick: (value: string) => void }) {
  const hexOf = (value: string) => (value ? figure.swatch(props.look, props.group, value) : figure.hairOf(props.look)).hex;
  return (
    <Choice label={t("Colour: {part}", { part: props.group.title })} class="swatches" item="swatch" pulled values={props.colour.values} value={figure.colourOf(props.look, props.colour.key)} name={(v) => (v ? figure.swatch(props.look, props.group, v).name : t("Same as the hair"))} style={(v) => ({ "--dye": hexOf(v), "--on-dye": isLight(hexOf(v)) ? "#1b1a18" : "#fff" })} onPick={props.onPick}>
      {(value) => <Show when={!value}><Glyph name="IconLink" size={16} /></Show>}
    </Choice>
  );
}
