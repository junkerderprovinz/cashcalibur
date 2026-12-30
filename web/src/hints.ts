import { t } from "./i18n.ts";

/** The verb a hint starts with: a mouse clicks, a finger taps. */
export const tap = () => (matchMedia("(hover: hover)").matches ? t("Click") : t("Tap"));
