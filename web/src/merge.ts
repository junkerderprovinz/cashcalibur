/** What a window saves: the fields that were changed in it, and the others as they are by then, since another device may have changed those. */
export const onlyChanges = <T extends object>(opened: T, typed: T, now: T): T =>
  Object.fromEntries((Object.keys(typed) as (keyof T)[]).map((key) => [key, JSON.stringify(typed[key]) === JSON.stringify(opened[key]) ? now[key] : typed[key]])) as T;
