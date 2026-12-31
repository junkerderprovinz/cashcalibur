import type { SignInMark } from "@glimstone/core";
import { createMemo } from "solid-js";
import { inAccent } from "./logo-colour.ts";
import logo from "./logo.svg?raw";
import { look } from "./look.ts";

/** The logo for the pictures of the sign-in page, centred on the rim, since the sword sticks out at the top. */
export const signInMark = (accent: string): SignInMark => ({ svg: inAccent(logo, accent), middle: [414, 479.65], colours: ["#10243f", "#1d4370", "#2f6bb0", "#5d9be0", "#f2c65a"] });

/** The logo as a picture, its rim in the accent colour of this device. */
export function Logo(props: { class?: string; alt?: string; size?: number }) {
  const src = createMemo(() => `data:image/svg+xml,${encodeURIComponent(inAccent(logo, look().accent))}`);
  return <img class={props.class} src={src()} alt={props.alt ?? ""} width={props.size} height={props.size} />;
}
