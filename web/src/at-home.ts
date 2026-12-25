/** Endings that only mean something in the network around the server, the same ones it knows itself. */
const INSIDE = /\.(local|localhost|internal|lan|home|arpa|fritz\.box)$/;
/** Loopback, private and link-local addresses, and those a private network such as Tailscale hands out. */
const PRIVATE = [/^(0|10|127)\.[\d.]+$/, /^192\.168\.[\d.]+$/, /^169\.254\.[\d.]+$/, /^172\.(1[6-9]|2\d|3[01])\.[\d.]+$/, /^100\.(6[4-9]|[7-9]\d|1[01]\d|12[0-7])\.[\d.]+$/, /^\[(::1|f[cd]|fe[89ab])/];

/** The host outside the own network that an address leads to, or null while everything stays at home. */
export function goesTo(address: string): string | null {
  const typed = address.trim();
  const url = typed.includes("://") ? typed : `http://${typed}`;
  if (!URL.canParse(url)) return null;
  const host = new URL(url).hostname.replace(/\.$/, "");
  const inside = (!host.includes(".") && !host.startsWith("[")) || INSIDE.test(host) || PRIVATE.some((p) => p.test(host));
  return inside ? null : host;
}
