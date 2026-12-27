/** The verb a hint starts with: a mouse clicks, a finger taps. */
export const tap = () => (matchMedia("(hover: hover)").matches ? "Klick" : "Tipp");
