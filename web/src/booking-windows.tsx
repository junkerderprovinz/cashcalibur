import type { Accessor, JSX } from "solid-js";
import type { FrameParts } from "./ui.tsx";

export const BookingBody = (_props: { id: string; frame: (p: Accessor<FrameParts>) => JSX.Element }): JSX.Element => null;
export const FreeSheet = (): JSX.Element => null;
export const ComingSheet = (_props: { id: string }): JSX.Element => null;
export const AddSheet = (_props: { monthly?: boolean; account?: string }): JSX.Element => null;
export const FilterSheet = (): JSX.Element => null;
export const BulkSheet = (): JSX.Element => null;
