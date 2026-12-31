import { For, Index, Show, createEffect, createMemo, createSignal, on, onCleanup, type JSX } from "solid-js";
import { thisMonth, today } from "./calendar.ts";
import { toCategory } from "./charts.tsx";
import { coinWorth, drawCoin, stepCoins, type Coin, type Jar } from "./coin-jar.ts";
import type { Art, Expected, Tint } from "./data.ts";
import { currencySign, daysBetween, euros, money, monthShort, shortDay, tinyDay } from "./format.ts";
import { tap } from "./hints.ts";
import { named, t } from "./i18n.ts";
import { span, still } from "./motion.ts";
import { monthRange, nextDayOf } from "./periods.ts";
import { freeLabel, freeLine, isShort, leftLabel, paid } from "./shortfall.ts";
import { set, state, type HeadId } from "./state.ts";
import { dayOf, free, isVague, open, openComing, payday, placeOf, spentParts } from "./store.ts";
import { Picture, Rolling, go, hue, useWidth } from "./ui.tsx";

const artOf = (b: Expected) => {
  const { category, sub } = placeOf(b);
  const c = state.categories.find((x) => x.name === category);
  return c?.subs.find((s) => s.name === sub)?.art ?? c?.art ?? null;
};

/** The free amount with what it is made of. The whole block opens the explanation. */
function Figure(props: { label: string; value: number; line: string }) {
  const f = createMemo(free);
  return (
    <button type="button" class="hero glim-hue" aria-label={t("What the free amount is made of")} onClick={() => open({ kind: "free" })}>
      <span class="hero-label">{props.label}</span>
      <span class="hero-figure glim-num"><Rolling value={Math.abs(props.value)} format={money} /></span>
      <span class="hero-line">{props.line}</span>
      <span class="hero-sum">
        <span><b class="glim-num">{euros(f().balance)}</b>{f().from ? t("in {account}", { account: named(f().from!) }) : t("in the account")}</span><i aria-hidden="true">−</i><span><b class="glim-num">{euros(f().owed)}</b>{t("still to be debited")}</span>
        <Show when={f().aside > 0}><i aria-hidden="true">−</i><span><b class="glim-num">{euros(f().aside)}</b>{t("set aside")}</span></Show>
      </span>
    </button>
  );
}

// The road to payday. A share of 0 is its start, HERE is today and 1 the day of the salary.
const HERE = 0.17;
const SIZES = { small: { w: 388, h: 268, from: -24, to: 318, wave: 1.35, high: 17 }, large: { w: 820, h: 272, from: -24, to: 728, wave: 2.3, high: 20 } };
type Size = (typeof SIZES)["small"];
const ARROW = "M10 3h8v28h7L14 45 3 31h7z";
const spot = (s: Size, t: number) => ({ x: s.from + t * (s.to - s.from), y: s.h / 2 + 14 + s.high * Math.sin(t * Math.PI * 2 * s.wave + 0.5) });
/** The line of the road and how long it is up to each of its points. */
function routeOf(s: Size) {
  const n = 120;
  const points = Array.from({ length: n + 1 }, (_, i) => spot(s, i / n));
  const lengths = [0];
  points.slice(1).forEach((p, i) => lengths.push(lengths[i] + Math.hypot(p.x - points[i].x, p.y - points[i].y)));
  return { path: points.map((p, i) => `${i ? "L" : "M"}${p.x.toFixed(1)} ${p.y.toFixed(1)}`).join(""), lengths };
}

function Road() {
  const width = useWidth();
  const s = createMemo(() => (width() === "phone" ? SIZES.small : SIZES.large));
  const route = createMemo(() => routeOf(s()));
  const f = createMemo(free);
  const [picked, setPicked] = createSignal(0);
  const day = () => Math.min(picked(), f().days);
  const [held, setHeld] = createSignal(false);
  const [away, setAway] = createSignal(false);
  let box!: HTMLDivElement;
  let coin!: HTMLDivElement;
  let trail!: SVGPathElement;
  let edge!: SVGPathElement;
  let at = 0;
  let frame = 0;

  const put = (t: number) => {
    at = t;
    const { lengths } = route();
    const last = lengths.length - 1;
    const p = spot(s(), t);
    const i = Math.min(last - 1, Math.floor(t * last));
    const gone = lengths[i] + (lengths[i + 1] - lengths[i]) * (t * last - i);
    coin.style.insetInlineStart = `${(p.x / s().w) * 100}%`;
    coin.style.top = `${(p.y / s().h) * 100}%`;
    coin.style.setProperty("--turn", `${((gone - lengths[Math.round(HERE * last)]) / 20) * 57.3}deg`);
    for (const el of [trail, edge]) el.setAttribute("stroke-dasharray", `${gone} ${lengths[last] * 2}`);
    box.querySelectorAll<HTMLElement>("[data-at]").forEach((el) => el.toggleAttribute("data-passed", Number(el.dataset.at) < t - 0.004));
  };
  const roll = (to: number, long: number) => {
    cancelAnimationFrame(frame);
    if (still() || !long) return put(to);
    const from = at;
    const start = performance.now();
    const tick = (now: number) => {
      const p = Math.min(1, Math.max(0, (now - start) / long));
      put(from + (to - from) * (1 - (1 - p) ** 3));
      if (p < 1) frame = requestAnimationFrame(tick);
    };
    frame = requestAnimationFrame(tick);
  };
  const share = (n: number) => HERE + (n / f().days) * (1 - HERE);
  createEffect(on(s, () => { setPicked(0); setAway(false); put(still() ? HERE : 0); roll(HERE, span("--ct-coin-dur")); }));
  createEffect(on([() => f().debits, () => f().days], () => put(at), { defer: true }));
  onCleanup(() => cancelAnimationFrame(frame));

  const under = (x: number) => { const r = box.getBoundingClientRect(); return Math.min(1, Math.max(HERE, (((x - r.left) / r.width) * s().w - s().from) / (s().to - s().from))); };
  const dayAt = (t: number) => Math.round(((t - HERE) / (1 - HERE)) * f().days);
  const move = (e: PointerEvent) => {
    if (!held()) return;
    const t = under(e.clientX);
    cancelAnimationFrame(frame);
    put(t);
    setPicked(dayAt(t));
  };
  /** A tap beside the pictures sends the coin there, where it waits until it is tapped or left. */
  const send = (e: MouseEvent) => {
    if ((e.target as Element).closest("button, [role=slider]")) return;
    const n = dayAt(under(e.clientX));
    coin.focus({ preventScroll: true, focusVisible: false } as FocusOptions);
    setPicked(n);
    setAway(n > 0);
    roll(share(n), span("--ct-coin-dur") * 0.35);
  };
  const back = () => { setHeld(false); setAway(false); setPicked(0); roll(HERE, span("--ct-coin-dur") * 0.35); };
  const key = (e: KeyboardEvent) => {
    const to = { ArrowRight: day() + 1, ArrowUp: day() + 1, ArrowLeft: day() - 1, ArrowDown: day() - 1, Home: 0, End: f().days }[e.key];
    if (to === undefined) return;
    e.preventDefault();
    const n = Math.min(f().days, Math.max(0, to));
    setPicked(n);
    roll(share(n), span("--ct-coin-dur") * 0.2);
  };
  const then = () => nextDayOf(today(), day());
  const left = () => (day() ? Math.round(f().left - ((f().left - f().atPayday) / f().days) * day()) : f().left);
  const place = (t: number): JSX.CSSProperties => { const p = spot(s(), t); return { "inset-inline-start": `${(p.x / s().w) * 100}%`, top: `${(p.y / s().h) * 100}%` }; };
  const label = () => (day() ? leftLabel(left(), day() < f().days ? then() : undefined) : freeLabel());
  const said = () => {
    const short = isShort(left());
    if (!day()) return `${t("Today")}, ${short ? t("{sum} short", { sum: money(-left()) }) : money(Math.abs(left()))}`;
    return t(short ? "{day}, about {sum} short" : "{day}, about {sum}", { day: shortDay(then()), sum: euros(Math.abs(left())) });
  };
  return (
    <section class="head-road">
      <Figure label={label()} value={left()} line={day() ? t("If you keep spending as you have so far") : freeLine()} />
      <div ref={box} class="road glim-hue" style={{ "aspect-ratio": `${s().w} / ${s().h}` }} data-held={held() ? "" : undefined} onClick={send}>
        <svg viewBox={`0 0 ${s().w} ${s().h}`} aria-hidden="true">
          <path class="road-edge" d={route().path} transform="translate(0 6)" />
          <path ref={edge} class="road-gold-edge" d={route().path} transform="translate(0 6)" />
          <path class="road-top" d={route().path} />
          <path ref={trail} class="road-gold" d={route().path} />
          <path class="road-line" d={route().path} />
        </svg>
        <button type="button" class="road-end" style={place(1)} aria-label={paid() ? t("Payday, {sum} on {day}", { sum: money(payday().amount), day: shortDay(payday().day) }) : t("End of the month on {day}", { day: shortDay(payday().day) })} onClick={() => (paid() ? openComing(payday()) : open({ kind: "free" }))}>
          <b>{paid() ? t("Payday") : t("Month end")}</b><small>{tinyDay(payday().day)}</small><svg viewBox="0 0 28 48" aria-hidden="true"><path d={ARROW} /></svg><Picture art={paid() ? artOf(payday()) : "z-kalender"} letter={payday().name} /><i /><i /><i />
        </button>
        <For each={f().debits}>
          {(b, i) => {
            const along = () => share(Math.min(f().days, daysBetween(today(), b.day)));
            return (
              <button type="button" class={i() % 2 === 0 ? "stop up" : "stop"} data-at={along()} style={{ ...place(along()), "--i": i() }} aria-label={t(isVague(b) ? "{name}, {sum} in {month}" : "{name}, {sum} on {day}", { name: b.name, sum: money(-b.amount), month: dayOf(b), day: dayOf(b) })} onClick={() => openComing(b)}>
                <span><Picture art={artOf(b)} letter={b.name} /></span>
                <b class="glim-num">{euros(-b.amount)}</b><small>{isVague(b) ? monthShort(b.day.slice(0, 7)) : tinyDay(b.day)}</small>
              </button>
            );
          }}
        </For>
        <div
          ref={coin} class="road-coin" role="slider" tabIndex={0} aria-label={t("Look ahead to a day before payday")} aria-valuemin={0} aria-valuemax={f().days} aria-valuenow={day()} aria-valuetext={said()}
          onPointerDown={(e) => { e.currentTarget.setPointerCapture(e.pointerId); setHeld(true); }} onPointerMove={move} onPointerUp={back} onPointerCancel={back} onKeyDown={key} onBlur={() => { if (day() > 0) back(); }}
        ><i aria-hidden="true" /></div>
      </div>
      <p class="from center">{t(away() ? "{tap} the coin and it rolls back to today." : "{tap} the road or drag the coin to see what will be left on that day.", { tap: tap() })}</p>
    </section>
  );
}

const [W, H] = [264, 250];
const PULL = 0.34;
/** The coins fall at the same speed on every screen, however often it draws. */
const STEP = 1000 / 60;
/** Pours the coins into the glass and keeps them moving for as long as somebody can see it. Returns what stops it. */
function pour(canvas: HTMLCanvasElement, gold: number, grey: number, sign: string) {
  const dots = Math.min(3, devicePixelRatio || 1) * 1.5;
  canvas.width = W * dots;
  canvas.height = H * dots;
  const g = canvas.getContext("2d")!;
  const n = gold + grey;
  const jar: Jar = { left: 15, right: W - 15, floor: H - 15, round: 46, neck: 54, gx: 0, gy: PULL };
  const r = Math.min(17, Math.sqrt((0.62 * (W - 30) * (H - 72)) / (Math.max(1, n) * Math.PI)));
  const faces = [drawCoin(r, dots, "gold", sign), drawCoin(r, dots, "silver", sign)];
  const coins: Coin[] = [];
  const add = () => { const i = coins.length; const x = W / 2 + (((i * 53) % 100) / 100 - 0.5) * (W - 150); coins.push({ x, y: -r - (i % 3) * r, px: x - (((i * 31) % 10) - 5) * 0.12, py: -r - (i % 3) * r - 2, r, a: i * 1.7, silver: i >= gold }); };
  const paint = () => {
    g.setTransform(dots, 0, 0, dots, 0, 0);
    g.clearRect(0, 0, W, H);
    for (const c of coins) { g.save(); g.translate(c.x, c.y); g.rotate(c.a); g.drawImage(faces[c.silver ? 1 : 0], -r - 1, -r - 1, 2 * r + 2, 2 * r + 2); g.restore(); }
  };
  const long = span("--ct-coin-dur");
  if (still() || !long) {
    while (coins.length < n) { add(); for (let i = 0; i < 6; i++) stepCoins(coins, jar, null); }
    for (let i = 0; i < 200; i++) stepCoins(coins, jar, null);
    paint();
    return () => {};
  }
  let frame = 0;
  let calm = 0;
  let finger: { x: number; y: number } | null = null;
  let lean = 0;
  let push = 0;
  let seen = false;
  let last = 0;
  let owed = 0;
  let played = 0;
  const step = () => {
    played += STEP;
    const want = Math.min(n, Math.ceil((played / (long * 0.8)) * n));
    while (coins.length < want) add();
    push *= 0.9;
    jar.gx = lean + push;
    const speed = stepCoins(coins, jar, finger);
    calm = coins.length === n && !finger && speed < 0.05 ? calm + 1 : 0;
  };
  const tick = (now: number) => {
    owed = Math.min(3 * STEP, owed + Math.max(0, now - last));
    last = now;
    for (; owed >= STEP; owed -= STEP) step();
    paint();
    frame = calm < 40 ? requestAnimationFrame(tick) : 0;
  };
  const wake = () => { calm = 0; if (!seen || frame) return; last = performance.now(); frame = requestAnimationFrame(tick); };
  const point = (e: PointerEvent) => { const b = canvas.getBoundingClientRect(); finger = { x: ((e.clientX - b.left) / b.width) * W, y: ((e.clientY - b.top) / b.height) * H }; wake(); };
  const gone = () => { finger = null; };
  const tilt = (e: DeviceOrientationEvent) => { if (e.gamma === null) return; const x = Math.sin((Math.max(-60, Math.min(60, e.gamma)) * Math.PI) / 180) * PULL; if (Math.abs(x - lean) > 0.02) { lean = x; wake(); } };
  const strip = canvas.closest(".swipe")!;
  let was = strip.scrollLeft;
  // The strip carries the glass along, so its coins lag behind and slosh.
  const slosh = () => { const to = strip.scrollLeft; push = Math.max(-0.7, Math.min(0.7, push + (to - was) * 0.02)); was = to; wake(); };
  const watch = new IntersectionObserver(([e]) => {
    seen = e.isIntersecting;
    if (seen) return wake();
    cancelAnimationFrame(frame);
    frame = 0;
  });
  watch.observe(canvas);
  const off = new AbortController();
  const { signal } = off;
  for (const name of ["pointermove", "pointerdown"] as const) canvas.addEventListener(name, point, { signal });
  for (const name of ["pointerleave", "pointerup", "pointercancel"] as const) canvas.addEventListener(name, gone, { signal });
  strip.addEventListener("scroll", slosh, { passive: true, signal });
  addEventListener("deviceorientation", tilt, { signal });
  return () => { cancelAnimationFrame(frame); watch.disconnect(); off.abort(); };
}

function JarHead() {
  const f = createMemo(free);
  const each = () => coinWorth(Math.max(0, f().left) + f().owed);
  const gold = createMemo(() => Math.max(0, Math.round(f().left / each())));
  const grey = createMemo(() => Math.round(f().owed / each()));
  let view!: HTMLCanvasElement;
  createEffect(on([gold, grey, currencySign], (all) => onCleanup(pour(view, ...all))));
  return (
    <section class="head-jar">
      <Figure label={freeLabel()} value={f().left} line={freeLine()} />
      <div class="jar" role="img" aria-label={t("A jar of coins, each one stands for {sum}. {gold} are free, {grey} are still to be debited.", { sum: euros(each()), gold: gold(), grey: grey() })}>
        <canvas ref={view} style={{ width: `${W}px`, height: `${H}px` }} />
        <i class="jar-glass" /><i class="jar-shine" /><i class="jar-rim" />
      </div>
      <p class="key" aria-hidden="true"><span><i class="gold" />{t("free")}</span><span><i class="silver" />{t("still to be debited")}</span></p>
      <p class="from center">{t("Each coin stands for {sum}. {tap} the jar and watch them tumble.", { sum: euros(each()), tap: tap() })}</p>
    </section>
  );
}

const R = 100;
const ROUND = 2 * Math.PI * R;
const APART = 0.37;
const FREE = t("Left to spend|until payday");
const SPENT = t("spent");
const LOOSE = t("No category");
interface Part { id: string; art: Art | null; sum: number; tint?: Tint; line: string; run: () => void }
/** The month as a circle: what is still free, what goes off soon and where the rest went. */
function CircleHead() {
  const [at, setAt] = createSignal<string | null>(null);
  const f = createMemo(free);
  const until = () => t("until {day}", { day: shortDay(payday().day) });
  const explain = () => open({ kind: "free" });
  const arcs = createMemo((): Part[] => {
    const r = monthRange(thisMonth());
    const spent = spentParts(r).map(({ name, sum }): Part => {
      const c = state.categories.find((x) => x.name === name);
      return { id: name ?? LOOSE, art: c ? c.art : "z-fragezeichen", tint: c?.hue, sum, line: SPENT, run: () => toCategory(name, r) };
    });
    const rest = spent.slice(7);
    return [
      { id: FREE, art: "geldbeutel", sum: f().left, line: until(), run: explain },
      { id: t("Still to be debited"), art: "z-kalender", sum: f().owed, line: until(), run: explain },
      ...spent.slice(0, 7),
      { id: t("{n} more", { n: rest.length }), art: "z-kiste", sum: rest.reduce((s, c) => s + c.sum, 0), line: SPENT, run: () => { set({ range: r, focus: null }); go("auswertung"); } },
    ].filter((a) => a.sum > 0);
  });
  const placed = createMemo(() => {
    const all = arcs().reduce((s, a) => s + a.sum, 0);
    let from = 0;
    return arcs().map((a) => { const len = (a.sum / all) * ROUND; const start = from; from += len; return { ...a, start, len }; });
  });
  const spots = createMemo(() => {
    const list = placed().map((p) => ({ ...p, a: ((p.start + p.len / 2) / ROUND) * 2 * Math.PI }));
    // Small shares lie close together, so their pictures make room for each other.
    for (let k = 0; k < 60; k++) list.forEach((s, i) => { const last = list.at(i - 1)!; const d = APART - (s.a - last.a + (i ? 0 : 2 * Math.PI)); if (d > 0) { last.a -= d / 2; s.a += d / 2; } });
    return list;
  });
  const here = () => arcs().find((a) => a.id === at()) ?? { id: FREE, sum: f().left, line: until(), run: explain };
  const pick = (id: string) => setAt(at() === id ? null : id);
  return (
    <section class="head-circle">
      <div class="circle glim-hue">
        <svg viewBox="0 0 380 340" aria-hidden="true"><g transform="translate(190 170) rotate(-90)">
          <circle r={R} class="arc track" />
          <Index each={placed()}>{(a, i) => <circle r={R} class={`arc ${a().id === FREE ? "own" : a().tint === undefined ? "grey" : "glim-hue-own"}${here().id !== a().id && at() ? " dim" : ""}`} style={{ ...hue(a().tint), "--i": i, "--round": ROUND }} stroke-dasharray={`${Math.max(1.5, a().len - 3)} ${ROUND}`} stroke-dashoffset={-a().start - 1.5} onClick={() => pick(a().id)} />}</Index>
        </g></svg>
        <Index each={spots()}>{(p, i) => <button type="button" class="spot" aria-pressed={at() === p().id} aria-label={`${named(p().id)}, ${euros(p().sum)}`} style={{ "inset-inline-start": `${50 + (Math.sin(p().a) * 146 * 100) / 380}%`, top: `${50 - (Math.cos(p().a) * 142 * 100) / 340}%`, "--i": i }} onClick={() => pick(p().id)}><Picture art={p().art} letter={named(p().id)} /></button>}</Index>
        <button type="button" class="circle-mid" aria-label={here().id === FREE ? t("What the free amount is made of") : t("View {name}", { name: named(here().id) })} onClick={() => here().run()}>
          <span class="hero-label">{isShort(here().sum) ? t("You are short by") : named(here().id)}</span>
          <span class="hero-figure glim-num"><Rolling value={Math.abs(here().sum)} format={euros} /></span>
          <span class="from">{here().line}</span>
        </button>
      </div>
      <p class="hero-line center"><Show when={!isShort(f().left)}>{t(paid() ? "That is {sum} a day until payday." : "That is {sum} a day until the end of the month.", { sum: euros(f().perDay) })} </Show>{t("{sum} is still to be debited, and that is already taken off.", { sum: euros(f().owed) })}</p>
      <p class="from center">{t("{tap} a part to see what is behind it.", { tap: tap() })}</p>
    </section>
  );
}
export const HEADS: { id: HeadId; name: string; body: () => JSX.Element }[] = [{ id: "weg", name: t("Road"), body: () => <Road /> }, { id: "glas", name: t("Coin jar"), body: () => <JarHead /> }, { id: "kreis", name: t("Circle"), body: () => <CircleHead /> }];
