import { Show, type JSX } from "solid-js";
import type { Art } from "./data.ts";
import { Bar, Picture, Row } from "./ui.tsx";

/** A goal, a loan or a collection in a list: its picture, how far it is and what is left. */
export function ThingRow(props: { art: Art; name: string; sub?: JSX.Element; value: string; under?: string; share?: number; over?: boolean; onClick: () => void }) {
  return (
    <Row
      class="thing" name={props.name} sub={props.sub} value={props.value} under={props.under}
      tile={<span class="tile art" aria-hidden="true"><Picture art={props.art} letter={props.name} /></span>}
      below={<Show when={props.share !== undefined}><Bar share={props.share!} over={props.over} /></Show>}
      onClick={() => props.onClick()}
    />
  );
}
export const Portrait = (props: { art: Art; name?: string }) => <span class="portrait" aria-hidden="true"><Picture art={props.art} letter={props.name} /></span>;
