import type { Accessor, JSX } from "solid-js";
import type { FrameParts } from "./ui.tsx";

export const ConnectSteps = (_props: { done: (name: string) => void; frame: (p: Accessor<FrameParts>) => JSX.Element; first?: string; bank?: string }): JSX.Element => null;
export const BankSheet = (_props: { name: string }): JSX.Element => null;
export const connected = (_name: string) => {};
