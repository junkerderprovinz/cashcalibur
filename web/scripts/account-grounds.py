"""Picks the colour of the card under every picture and writes src/account-grounds.ts.

python web/scripts/account-grounds.py (needs Pillow and numpy)
"""
from pathlib import Path

import numpy as np
from PIL import Image

WEB = Path(__file__).resolve().parent.parent
WHITE = "#FFFFFF"
# Ground, ink and the hue it answers to. The deep ones carry white, the light ones a dark ink of their own hue.
GROUNDS = {
    "#A31A2F": (WHITE, 20), "#9C1854": (WHITE, 0), "#882879": (WHITE, 335), "#6B31A7": (WHITE, 302),
    "#473DB3": (WHITE, 280), "#1649AE": (WHITE, 262), "#005285": (WHITE, 245), "#02576D": (WHITE, 222),
    "#005957": (WHITE, 192), "#005A40": (WHITE, 165), "#005C21": (WHITE, 148),
    "#FFB3C1": ("#4A0716", 10), "#FFAF8F": ("#47150A", 38), "#FFC36B": ("#3F1E00", 65), "#FFD84D": ("#352400", 92),
    "#8FE3B4": ("#00301A", 158), "#7FDDE0": ("#002F33", 200), "#9CCBFF": ("#05264D", 250), "#CDB8FF": ("#2A1060", 300),
}
SLATE, SILVER = "#404E60", "#CBD5E1"
# Brown, gold and orange have no ground of their own that is neither muddy nor swallows them, so these stand in.
BROWN = {"#FFC36B": 0.6, "#FFAF8F": 0.55, "#FFD84D": 0.45}
GOLD = {"#6B31A7": 0.4, "#473DB3": 0.38, "#882879": 0.38, "#A31A2F": 0.3}
ORANGE = {"#882879": 0.45, "#9C1854": 0.5, "#6B31A7": 0.4, "#FFD84D": 0.4}
INKS = {ground: ink for ground, (ink, _) in GROUNDS.items()} | {SLATE: WHITE, SILVER: "#1B2735"}


def linear(c):
    return np.where(c <= 0.04045, c / 12.92, ((c + 0.055) / 1.055) ** 2.4)


def oklab(rgb):
    to_lms = np.array([[0.4122214708, 0.5363325363, 0.0514459929], [0.2119034982, 0.6806995451, 0.1073969566], [0.0883024619, 0.2817188376, 0.6299787005]])
    to_lab = np.array([[0.2104542553, 0.793617785, -0.0040720468], [1.9779984951, -2.428592205, 0.4505937099], [0.0259040371, 0.7827717662, -0.808675766]])
    return np.cbrt(linear(rgb) @ to_lms.T) @ to_lab.T


def of(code):
    return oklab(np.array([int(code[i : i + 2], 16) / 255 for i in (1, 3, 5)]))


def apart(a, b):
    return np.abs((a - b + 180) % 360 - 180)


def ground_for(path, used):
    pixels = np.asarray(Image.open(path).convert("RGBA").resize((64, 64), Image.LANCZOS), float).reshape(-1, 4) / 255
    lab = oklab(pixels[pixels[:, 3] > 0.8][:, :3])
    light, chroma, hue = lab[:, 0], np.hypot(lab[:, 1], lab[:, 2]), np.degrees(np.arctan2(lab[:, 2], lab[:, 1])) % 360
    coloured = chroma > 0.045
    brown = coloured & (hue > 30) & (hue < 85) & (chroma < 0.125) & (light < 0.72)
    gold = coloured & ~brown & (hue >= 66) & (hue < 108)
    orange = coloured & ~brown & (hue > 38) & (hue < 66)
    plain = coloured & ~brown & ~gold & ~orange
    votes = dict.fromkeys(INKS, 0.0)
    for ground, (_, own) in GROUNDS.items():
        votes[ground] += (chroma * np.exp(-((apart(hue, own) / 20) ** 2)))[plain].sum()
    for kin, among in ((BROWN, brown), (GOLD, gold), (ORANGE, orange)):
        for ground, share in kin.items():
            votes[ground] += share * chroma[among].sum()
    grey = 0.012 * (~coloured).sum()
    votes[SLATE] += grey
    votes[SILVER] += grey

    def score(ground):
        distance = np.linalg.norm(lab - of(ground), axis=1)
        lost = np.clip((0.24 - distance) / 0.1, 0, 1).mean()
        rich = 1 if INKS[ground] == WHITE else 0.85
        return rich * votes[ground] * (1 - lost) ** 3 * (0.4 + distance.mean())

    scores = {ground: score(ground) for ground in votes}
    # Of those that suit about equally well the rarest, so that a page of accounts is not all of one colour.
    return min((g for g in scores if scores[g] > 0.85 * max(scores.values())), key=lambda g: (used[g], -scores[g]))


def main():
    arts = {ground: [] for ground in INKS}
    for path in sorted((WEB / "public/kat").glob("weich-*.webp")):
        arts[ground_for(path, {ground: len(names) for ground, names in arts.items()})].append(path.stem.removeprefix("weich-"))
    lines = [f'  ["{ground}", "{INKS[ground]}", "{" ".join(names)}"],' for ground, names in arts.items()]
    text = "\n".join(["/** Written by scripts/account-grounds.py: [ground, ink, pictures that stand on it] */", "export const GROUNDS: [ground: string, ink: string, arts: string][] = [", *lines, "];", ""])
    (WEB / "src/account-grounds.ts").write_text(text, encoding="utf-8", newline="\n")


if __name__ == "__main__":
    main()
