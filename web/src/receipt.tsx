import { For, Match, Show, Switch, createSignal, onMount, type Accessor } from "solid-js";
import { useBusy } from "./busy.ts";
import type { Booking } from "./data.ts";
import { farDay, money } from "./format.ts";
import { usualEnd } from "./guarantee.ts";
import { named, t } from "./i18n.ts";
import { pickFile } from "./pick-file.ts";
import { othersOn, partsOf, whyWhole, type Reading } from "./receipt-parts.ts";
import { send, set, state } from "./state.ts";
import { attempt, confided, nameOfBooking, patchBooking, sayDone, setKi, tell } from "./store.ts";
import { Action, CategoryTile, Drop, Row, Tile, Typing, type FrameParts } from "./ui.tsx";
import { DateWheels } from "./wheels.tsx";
import { ask } from "./wire.ts";

const LONGEST = 2000;
/** In years. Some makers stand in for a mattress or a pan that long. */
const LONGEST_GUARANTEE = 30;
/** A photo in the size the assistant takes. What the browser cannot draw, such as a PDF, stays as it is. */
export async function smaller(file: Blob): Promise<Blob> {
  const picture = await createImageBitmap(file).catch(() => null);
  if (!picture) return file;
  const scale = Math.min(1, LONGEST / Math.max(picture.width, picture.height));
  const canvas = Object.assign(document.createElement("canvas"), { width: Math.round(picture.width * scale), height: Math.round(picture.height * scale) });
  canvas.getContext("2d")!.drawImage(picture, 0, 0, canvas.width, canvas.height);
  return new Promise((done) => canvas.toBlob((small) => done(small ?? file), "image/jpeg", 0.85));
}
/** Names the booking the photo hangs on or the account of a new one, since whoever holds the account decides whether the assistant may know of it. */
export const readReceipt = (photo: Blob, on: { booking?: string; account?: string }) => attempt(ask<Reading>("POST", `ki/receipt?${new URLSearchParams({ ...on })}`, photo));
export const attachReceipt = (id: string, file: Blob) => attempt(send(`bookings/${id}/receipt`, file, "PUT").then(() => true));

/** Hands over a photo from the camera or a file, unless the user thinks better of it. */
export async function pickReceipt(from: "camera" | "files", then: (file: File) => void) {
  const file = await (from === "camera" ? pickFile("image/*", true) : pickFile("image/*,application/pdf"));
  if (file) then(file);
}

/** The step in a booking's window for the photo of its receipt. */
export function useReceipt(b: Accessor<Booking>, done: () => void) {
  const upload = useBusy();
  const reader = useBusy();
  const reads = () => confided(b()) && state.ki.receipts;
  const name = () => nameOfBooking(b());
  const [dating, setDating] = createSignal(false);
  const read = (id: string, photo: Blob) => reader.run(async () => {
    const reading = await readReceipt(photo, { booking: id });
    if (reading) set({ readings: { ...state.readings, [id]: reading } });
  });
  const take = async (file: File) => {
    const { id } = b();
    const photo = await smaller(file);
    if ((await upload.run(() => attachReceipt(id, photo))) && reads() && photo.type !== "application/pdf") await read(id, photo);
  };

  const empty = (): FrameParts => ({ at: "receipt-new", back: done, foot: <Action label={t("Back")} glyph="IconBack" onClick={done} />, body: (
    <div class="stack">
      <p class="said">{t("Attach a photo of the receipt and you will find it with this transaction again.")}{reads() ? ` ${t("Your AI also reads what is on it.")}` : ""}</p>
      <div class="pair">
        <Action label={t("Choose a file")} glyph="IconUpload" wide disabled={upload.busy()} onClick={() => pickReceipt("files", take)} />
        <Action label={t("Take a photo")} glyph="IconReceipt" main wide disabled={upload.busy()} onClick={() => pickReceipt("camera", take)} />
      </div>
    </div>
  ) });
  const full = (): FrameParts => {
    const { id } = b();
    const url = `/api/bookings/${id}/receipt`;
    const [paper, setPaper] = createSignal(false);
    let photo!: HTMLImageElement;
    onMount(() => { photo.onerror = () => setPaper(true); photo.src = `${url}?at=${Date.now()}`; });
    const reading = (): Reading | undefined => state.readings[id];
    const known = () => state.categories.map((c) => c.name);
    const others = () => (reading() && !b().split ? othersOn(reading()!, b(), known()) : []);
    const again = async () => {
      if (!state.ki.receipts && !(await setKi({ receipts: true }))) return;
      const kept = await attempt(fetch(url).then((r) => r.blob()));
      if (kept) await read(id, kept);
    };
    const remove = async () => {
      if (!(await upload.run(() => attempt(send(`bookings/${id}/receipt?since=${state.rev}`, {}, "DELETE").then(() => true))))) return;
      const { [id]: _gone, ...readings } = state.readings;
      set({ readings });
      done();
      sayDone(t("The receipt has been removed."));
    };
    const divide = async () => {
      const parts = partsOf(others());
      const title = name();
      if (!(await upload.run(() => tell({ do: "split", id, parts })))) return;
      done();
      sayDone(t("{name} is now split into {n} parts.", { name: title, n: parts.length + 1 }));
    };
    return { at: "receipt", back: done, foot: <><Drop label={t("Remove")} ask={t("Really remove?")} disabled={upload.busy()} onClick={remove} /><Action label={t("Back")} glyph="IconBack" onClick={done} /><Show when={!reader.busy() && others().length}><Action label={t("Split it like this")} glyph="IconModules" main disabled={upload.busy()} onClick={divide} /></Show></>, body: (
      <div class="stack">
        <div class="rows"><Row class="at-guarantee" name={t("Warranty until")} sub={b().guarantee ? farDay(b().guarantee!) : t("You will hear from me in good time")} tile={<Tile art="z-kalender" />} onClick={() => setDating(true)} /></div>
        <Show when={!paper()} fallback={<div class="rows"><Row name={t("Open the receipt")} sub="PDF" tile={<Tile art="beleg" />} onClick={() => window.open(url, "_blank", "noopener")} /></div>}>
          <div class="receipt"><img ref={photo} alt={t("Receipt from {name} for {amount}", { name: name(), amount: money(-b().amount) })} style={{ width: "100%" }} /></div>
        </Show>
        <Switch>
          <Match when={reader.busy()}><Typing /></Match>
          <Match when={others().length}>
            <p class="said">{t("Your AI has read that not everything belongs to {category}:", { category: named(b().sub ?? b().category ?? "Ohne Kategorie") })}</p>
            <div class="rows"><For each={others()}>{(i) => <Row name={i.name} sub={named(i.place.sub ?? i.place.category)} tile={<CategoryTile name={i.place.category} sub={i.place.sub} />} value={money(i.amount / 100)} />}</For></div>
          </Match>
          <Match when={b().split}>{null}</Match>
          <Match when={reading()}>{(r) => <p class="from center">{whyWhole(r(), b(), known())}</p>}</Match>
          <Match when={confided(b()) && !paper()}><div class="rows"><Row name={t("Let the AI read it")} tile={<Tile art="c-ki" />} plain onClick={again} /></div></Match>
        </Switch>
      </div>
    ) };
  };
  const guarantee = (): FrameParts => {
    const usual = usualEnd(b().day);
    const [day, setDay] = createSignal(b().guarantee ?? usual);
    const back = () => setDating(false);
    const put = (until: string | null) => upload.run(async () => { if (await patchBooking(b().id, { guarantee: until })) back(); });
    const drop = async () => { await put(null); if (!b().guarantee) sayDone(t("The warranty has been removed.")); };
    return { at: "receipt-guarantee", title: t("How long does the warranty last?"), back, body: (
      <div class="stack">
        <div class="rows"><Row name={t("Two years")} sub={t("Until {day}", { day: farDay(usual) })} tile={<Tile art="z-kalender" />} plain picked={b().guarantee === usual} onClick={() => put(usual)} /></div>
        <DateWheels name={t("Another day")} value={day()} first={b().day} last={`${Number(b().day.slice(0, 4)) + LONGEST_GUARANTEE}-12-31`} onPick={setDay} />
      </div>
    ), foot: (
      <>
        <Show when={b().guarantee} fallback={<Action label={t("Back")} glyph="IconBack" onClick={back} />}><Action label={t("Remove")} glyph="IconTrash" disabled={upload.busy()} onClick={drop} /></Show>
        <Action label={t("Save")} glyph="IconSave" main disabled={upload.busy()} onClick={() => put(day())} />
      </>
    ) };
  };
  const at = () => (!b().receipt ? "receipt-new" : dating() ? "receipt-guarantee" : "receipt");
  return { at, parts: () => (!b().receipt ? empty() : dating() ? guarantee() : full()) };
}
