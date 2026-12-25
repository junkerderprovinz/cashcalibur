/** `px` and `py` are where a coin was one step ago, so its speed follows from the two places. */
export interface Coin { x: number; y: number; px: number; py: number; r: number; a: number; silver: boolean }
export interface Jar { left: number; right: number; floor: number; round: number; neck: number; gx: number; gy: number }

const MOST = 80;
/** What one coin stands for, in round sums, so that the glass never holds more than it can move. */
export function coinWorth(sum: number) {
  for (let ten = 1; ; ten *= 10) for (const n of [1, 2, 5]) if (sum / (n * ten) <= MOST) return n * ten;
}

const REACH = 26;
/** Moves all coins one step and says how fast the fastest one was. */
export function stepCoins(coins: Coin[], jar: Jar, finger: { x: number; y: number } | null) {
  let fastest = 0;
  for (const c of coins) {
    const vx = (c.x - c.px) * 0.985;
    const vy = (c.y - c.py) * 0.985;
    fastest = Math.max(fastest, Math.hypot(vx, vy));
    c.px = c.x;
    c.py = c.y;
    c.x += Math.max(-7, Math.min(7, vx)) + jar.gx;
    c.y += Math.max(-7, Math.min(7, vy)) + jar.gy;
    c.a += vx / c.r;
    if (finger) {
      const d = Math.hypot(c.x - finger.x, c.y - finger.y) || 1;
      const over = REACH + c.r - d;
      if (over > 0) { c.x += ((c.x - finger.x) / d) * over * 0.35; c.y += ((c.y - finger.y) / d) * over * 0.35; }
    }
  }
  const sorted = [...coins].sort((a, b) => a.x - b.x);
  for (let k = 0; k < 6; k++) {
    for (let i = 0; i < sorted.length; i++) {
      const a = sorted[i];
      for (let j = i + 1; j < sorted.length; j++) {
        const b = sorted[j];
        const dx = b.x - a.x;
        if (dx > a.r + b.r + 4) break;
        const dy = b.y - a.y;
        const d = Math.hypot(dx, dy) || 0.01;
        const over = a.r + b.r - d;
        if (over <= 0) continue;
        const nx = (dx / d) * over * 0.5;
        const ny = (dy / d) * over * 0.5;
        a.x -= nx; a.y -= ny; b.x += nx; b.y += ny;
      }
    }
    for (const c of coins) keep(c, jar);
  }
  // Friction, so that a heap comes to rest.
  for (const c of coins) if (Math.hypot(c.x - c.px, c.y - c.py) < 0.35) { c.px += (c.x - c.px) * 0.6; c.py += (c.y - c.py) * 0.6; }
  return fastest;
}
function keep(c: Coin, j: Jar) {
  const inset = c.y < j.neck ? Math.min(28, (j.neck - c.y) * 1.4) : 0;
  c.x = Math.max(j.left + inset + c.r, Math.min(j.right - inset - c.r, c.x));
  if (c.y > j.floor - c.r) c.y = j.floor - c.r;
  const low = j.floor - j.round;
  const mid = c.x < j.left + j.round ? j.left + j.round : c.x > j.right - j.round ? j.right - j.round : null;
  if (mid === null || c.y < low) return;
  const d = Math.hypot(c.x - mid, c.y - low);
  if (d > j.round - c.r) { c.x = mid + ((c.x - mid) / d) * (j.round - c.r); c.y = low + ((c.y - low) / d) * (j.round - c.r); }
}

const TONES = { gold: ["#FFE9A3", "#F6BE3B", "#C98712", "#A66A08"], silver: ["#F3F4F5", "#C3C8CD", "#8D949B", "#6C737A"] };
export function drawCoin(r: number, dots: number, tone: keyof typeof TONES, sign: string) {
  const c = document.createElement("canvas");
  c.width = c.height = Math.ceil((2 * r + 2) * dots);
  const g = c.getContext("2d")!;
  const [light, body, edge, deep] = TONES[tone];
  g.scale(dots, dots);
  g.translate(r + 1, r + 1);
  const disc = (radius: number, fill: string | CanvasGradient) => { g.beginPath(); g.arc(0, 0, radius, 0, 2 * Math.PI); g.fillStyle = fill; g.fill(); };
  disc(r, edge);
  const face = g.createLinearGradient(-r, -r, r, r);
  face.addColorStop(0, light); face.addColorStop(0.45, body); face.addColorStop(1, edge);
  disc(r * 0.92, face);
  disc(r * 0.72, edge);
  const inner = g.createLinearGradient(r, r, -r, -r);
  inner.addColorStop(0, light); inner.addColorStop(0.5, body); inner.addColorStop(1, body);
  disc(r * 0.68, inner);
  g.fillStyle = deep;
  const font = (size: number) => { g.font = `700 ${size}px "IBM Plex Sans Variable", sans-serif`; };
  font(r * 0.95);
  font(r * 0.95 * Math.min(1, (r * 1.15) / g.measureText(sign).width));
  g.textAlign = "center";
  g.textBaseline = "middle";
  g.fillText(sign, 0, r * 0.06);
  return c;
}
