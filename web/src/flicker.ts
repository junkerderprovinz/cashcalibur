/** What a TAN generator reads from the blinking bars, following the rules of the banks for chipTAN (HHD 1.3 and 1.4). */

const CONTROL = 0x80;
const LETTERS = 0x40;
const LENGTH = 0x3f;
const hex = (n: number, places: number) => n.toString(16).toUpperCase().padStart(places, "0");

interface Part { control: string; data: string; digits: boolean; newer: boolean }

/** Splits the code of the bank into its start code and up to three fields. The known forms differ in how many places their lengths take. */
function partsOf(code: string, head: number, size: number): Part[] | undefined {
  let rest = code.slice(head);
  if (Number(code.slice(0, head)) !== rest.length) return;
  const cut = (n: number) => {
    const piece = rest.slice(0, n);
    rest = rest.slice(n);
    return piece;
  };
  const first = parseInt(cut(2), 16);
  let control = "";
  for (let more = (first & CONTROL) > 0; more; more = (parseInt(control.slice(-2), 16) & CONTROL) > 0) {
    if (!rest) return;
    control += cut(2);
  }
  const parts: Part[] = [];
  for (let length = first & LENGTH; parts.length < 4; length = Number(cut(size)) & LENGTH) {
    if (rest.length < length) return;
    const data = cut(length);
    parts.push({ control: parts.length ? "" : control, data, digits: /^\d*$/.test(data), newer: !!control });
    if (!rest) return parts;
  }
}

const inside = (p: Part) => (p.digits ? p.data + (p.data.length % 2 ? "F" : "") : [...p.data].map((c) => hex(c.charCodeAt(0), 2)).join(""));
function lengthOf(p: Part) {
  const bytes = inside(p).length / 2;
  if (!p.digits && !p.newer) return `1${hex(bytes, 1)}`;
  return hex(bytes + (p.digits ? 0 : LETTERS) + (p.control ? CONTROL : 0), 2);
}
/** Doubles every other digit, as on a credit card, only in hex. */
function luhn(text: string) {
  const crossSum = (n: number) => Math.floor(n / 10) + (n % 10);
  const sum = [...text].reduce((s, c, i) => s + (i % 2 ? crossSum(2 * parseInt(c, 16)) : parseInt(c, 16)), 0);
  return (10 - (sum % 10)) % 10;
}

/** The code with its lengths and check digits, as a generator expects it. Nothing comes back for a text that is none. */
export function flickerCode(code: string): string | undefined {
  const parts = partsOf(code, 3, 2) ?? partsOf(code, 3, 3) ?? partsOf(code, 2, 2);
  if (!parts) return;
  const body = parts.map((p) => lengthOf(p) + p.control + inside(p)).join("");
  const whole = hex(body.length / 2 + 1, 2) + body;
  const xor = [...whole].reduce((x, c) => x ^ parseInt(c, 16), 0);
  return whole + hex(luhn(parts.map((p) => p.control + inside(p)).join("")), 1) + hex(xor, 1);
}

/** Tells the generator where the code begins. */
const START = "0FFF";
/** The bars one picture after the other. The first bar is the clock, the others carry four bits, and of two digits the second goes first. */
export function frames(code: string): boolean[][] {
  const pairs = (START + code).match(/../g)!;
  return pairs.flatMap(([a, b]) => [b, a]).flatMap((digit) => {
    const bits = [1, 2, 4, 8].map((bit) => (parseInt(digit, 16) & bit) > 0);
    return [[true, ...bits], [false, ...bits]];
  });
}
