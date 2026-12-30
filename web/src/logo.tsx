import { createMemo } from "solid-js";
import { inAccent } from "./logo-colour.ts";
import logo from "./logo.svg?raw";
import { look } from "./look.ts";

/** The logo as a picture, its rim in the accent colour of this device. */
export function Logo(props: { class?: string; alt?: string; size?: number }) {
  const src = createMemo(() => `data:image/svg+xml,${encodeURIComponent(inAccent(logo, look().accent))}`);
  return <img class={props.class} src={src()} alt={props.alt ?? ""} width={props.size} height={props.size} />;
}
