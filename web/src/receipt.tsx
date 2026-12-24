import { For, Match, Show, Switch, createSignal, onMount, type Accessor } from "solid-js";
import { useBusy } from "./busy.ts";
import type { Booking } from "./data.ts";
import { money } from "./format.ts";
import { pickFile } from "./pick-file.ts";
import { othersOn, partsOf, type Reading } from "./receipt-parts.ts";
import { send, state } from "./state.ts";
import { attempt, nameOfBooking, say, setKi, tell } from "./store.ts";
import { Action, CategoryTile, Row, Tile, Typing, type FrameParts } from "./ui.tsx";
import { ask } from "./wire.ts";

const LONGEST = 2000;
/** A photo in the size the assistant takes. What the browser cannot draw, such as a PDF, stays as it is. */
export async function smaller(file: Blob): Promise<Blob> {
  const picture = await createImageBitmap(file).catch(() => null);
  if (!picture) return file;
  const scale = Math.min(1, LONGEST / Math.max(picture.width, picture.height));
  const canvas = Object.assign(document.createElement("canvas"), { width: Math.round(picture.width * scale), height: Math.round(picture.height * scale) });
  canvas.getContext("2d")!.drawImage(picture, 0, 0, canvas.width, canvas.height);
  return new Promise((done) => canvas.toBlob((small) => done(small ?? file), "image/jpeg", 0.85));
}
export const readReceipt = (photo: Blob) => attempt(ask<Reading>("POST", "ki/receipt", photo));
export const attachReceipt = (id: string, file: Blob) => attempt(send(`bookings/${id}/receipt`, file, "PUT").then(() => true));

/** Hands over a photo from the camera or a file, unless the user thinks better of it. */
export async function pickReceipt(from: "camera" | "files", then: (file: File) => void) {
  const file = await (from === "camera" ? pickFile("image/*", true) : pickFile("image/*,application/pdf"));
  if (file) then(file);
}

/** What was read stays until the app is closed, so nobody pays for reading the same receipt twice. */
const [readings, setReadings] = createSignal<Record<string, Reading>>({});

/** The step in a booking's window for the photo of its receipt. */
export function useReceipt(b: Accessor<Booking>, done: () => void) {
  const upload = useBusy();
  const reader = useBusy();
  const reads = () => state.ki.on && state.ki.receipts;
  const name = () => nameOfBooking(b());
  const read = (id: string, photo: Blob) => reader.run(async () => {
    const reading = await readReceipt(photo);
    if (reading) setReadings({ ...readings(), [id]: reading });
  });
  const take = async (file: File) => {
    const { id } = b();
    const photo = await smaller(file);
    if ((await upload.run(() => attachReceipt(id, photo))) && reads() && photo.type !== "application/pdf") await read(id, photo);
  };

  const empty = (): FrameParts => ({ at: "receipt-new", back: done, foot: <Action label="Zurück" glyph="IconBack" onClick={done} />, body: (
    <div class="stack">
      <p class="said">Häng ein Foto vom Kassenzettel an, dann findest du ihn bei dieser Buchung wieder.{reads() ? " Deine KI liest auch gleich, was drauf steht." : ""}</p>
      <Action label="Foto machen" glyph="IconFileImage" main wide disabled={upload.busy()} onClick={() => pickReceipt("camera", take)} />
      <Action label="Datei wählen" glyph="IconUpload" wide disabled={upload.busy()} onClick={() => pickReceipt("files", take)} />
    </div>
  ) });
  const full = (): FrameParts => {
    const { id } = b();
    const url = `/api/bookings/${id}/receipt`;
    const [paper, setPaper] = createSignal(false);
    let photo!: HTMLImageElement;
    onMount(() => { photo.onerror = () => setPaper(true); photo.src = `${url}?at=${Date.now()}`; });
    const reading = () => readings()[id];
    const others = () => (reading() && !b().split ? othersOn(reading()!, b(), state.categories.map((c) => c.name)) : []);
    const again = async () => {
      if (!state.ki.receipts && !(await setKi({ receipts: true }))) return;
      const kept = await attempt(fetch(url).then((r) => r.blob()));
      if (kept) await read(id, kept);
    };
    const remove = async () => {
      if (!(await upload.run(() => attempt(send(`bookings/${id}/receipt?since=${state.rev}`, {}, "DELETE").then(() => true))))) return;
      const { [id]: _gone, ...rest } = readings();
      setReadings(rest);
      done();
      say("Der Kassenzettel ist entfernt.");
    };
    const divide = async () => {
      const parts = partsOf(others());
      const title = name();
      if (!(await upload.run(() => tell({ do: "split", id, parts })))) return;
      done();
      say(`${title} ist auf ${parts.length + 1} Teile verteilt.`);
    };
    return { at: "receipt", back: done, foot: <><Action label="Entfernen" ask="Wirklich entfernen?" glyph="IconTrash" disabled={upload.busy()} onClick={remove} /><Action label="Zurück" glyph="IconBack" onClick={done} /></>, body: (
      <div class="stack">
        <Show when={!paper()} fallback={<div class="rows"><Row name="Kassenzettel öffnen" sub="PDF" tile={<Tile art="beleg" />} onClick={() => window.open(url, "_blank", "noopener")} /></div>}>
          <div class="receipt"><img ref={photo} alt={`Kassenzettel von ${name()} über ${money(-b().amount)}`} style={{ width: "100%" }} /></div>
        </Show>
        <Switch>
          <Match when={reader.busy()}><Typing /></Match>
          <Match when={others().length}>
            <p class="said">Deine KI hat gelesen, dass nicht alles zu {b().sub ?? b().category} gehört:</p>
            <div class="rows"><For each={others()}>{(i) => <Row name={i.name} sub={i.place.sub ?? i.place.category} tile={<CategoryTile name={i.place.category} sub={i.place.sub} />} value={money(i.amount / 100)} />}</For></div>
            <Action label="So aufteilen" glyph="IconModules" main wide disabled={upload.busy()} onClick={divide} />
          </Match>
          <Match when={reading()}>{(r) => <p class="from center">{r().complete ? "Auf dem Zettel ist nichts, was woanders hingehört." : "Deine KI konnte nicht alles auf dem Zettel lesen."}</p>}</Match>
          <Match when={state.ki.on && !paper() && !b().split}><div class="rows"><Row name="Von der KI lesen lassen" tile={<Tile art="c-ki" />} plain onClick={again} /></div></Match>
        </Switch>
      </div>
    ) };
  };
  return { at: () => (b().receipt ? "receipt" : "receipt-new"), parts: () => (b().receipt ? full() : empty()) };
}
