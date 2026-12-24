"""Paints the jet's skin and its item's icon. All of it is drawn here; no picture is read in.
Run from the mod's folder: python3 tools/paint.py"""
import pathlib
import numpy as np
from PIL import Image, ImageDraw, ImageFilter, ImageFont

K = 3  # drawn this many times larger, then shrunk
T = 42.0  # sheet pixels for a block; src/model.rs has the same
rng = np.random.default_rng(22)
A = pathlib.Path("assets/mobile_fighters/textures")


def cloud(size, cell, seed):
    r = np.random.default_rng(seed).random((size // cell + 2, size // cell + 2)) * 255
    return np.asarray(Image.fromarray(r.astype("uint8")).resize((size, size), Image.BICUBIC)).astype(float) / 255


N = 1024 * K
big = cloud(N, 95 * K, 1) * 0.7 + cloud(N, 40 * K, 2) * 0.3
fine = cloud(N, 9 * K, 3)
# The Raptor's two greys, with soft edges between them.
light, dark = np.array([157, 163, 170.0]), np.array([118, 124, 132.0])
mix = np.clip((big - 0.53) * 9 + 0.5, 0, 1)[..., None]
sheet = Image.fromarray(np.clip(light * (1 - mix) + dark * mix + (fine[..., None] - 0.5) * 12, 0, 255).astype("uint8"))
d = ImageDraw.Draw(sheet)
LINE, SEAM, PALE, SOOT, MARK = (90, 96, 104), (104, 110, 118), (184, 189, 194), (72, 75, 81), (82, 88, 97)


def font(size):
    return ImageFont.load_default(int(size * K))


class Deck:
    """The top or bottom drawing: across is blocks to the jet's left, along is blocks from the nose."""

    def __init__(self, mid, sign):
        self.mid, self.sign = mid, sign

    def p(self, across, along):
        return ((self.mid + self.sign * across * T) * K, (12 + along * T) * K)

    def line(self, pts, color=LINE, width=1.2, both=True):
        for s in (1, -1) if both else (1,):
            d.line([self.p(s * a, b) for a, b in pts], fill=color, width=round(width * K), joint="curve")

    def fill(self, pts, color, both=True):
        for s in (1, -1) if both else (1,):
            d.polygon([self.p(s * a, b) for a, b in pts], fill=color)


def zigzag(a, b, along, teeth, deep):
    return [(a + (b - a) * i / (teeth * 2), along + (deep if i % 2 else 0)) for i in range(teeth * 2 + 1)]


def star_and_bar(x, y, r):
    """The national marking in one dark grey, as stealth jets carry it: a star in a disc between bars."""
    d.rectangle([(x - 2 * r) * K, (y - r * 0.28) * K, (x + 2 * r) * K, (y + r * 0.28) * K], outline=MARK, width=2 * K)
    d.line([((x - 2 * r) * K, y * K), ((x + 2 * r) * K, y * K)], fill=MARK, width=round(1.6 * K))
    d.ellipse([(x - r) * K, (y - r) * K, (x + r) * K, (y + r) * K], fill=MARK)
    star = []
    for k in range(10):
        a, q = np.pi * k / 5, r * (0.96 if k % 2 == 0 else 0.37)
        star.append(((x + q * np.sin(a)) * K, (y - q * np.cos(a)) * K))
    d.polygon(star, fill=(172, 178, 184))


top, bottom = Deck(256, -1), Deck(768, 1)
lead = lambda x: 6.10 + (x - 1.30) * 4.0 / 4.43
trail = lambda x: 12.75 - (x - 1.30) * 1.35 / 4.43
for deck in (top, bottom):
    # Wing edges, flaps, and the lines between the panels.
    deck.fill([(1.3, lead(1.3)), (5.73, lead(5.73)), (5.73, lead(5.73) + 0.16), (1.3, lead(1.3) + 0.30)], PALE)
    deck.line([(1.3, lead(1.3) + 0.62), (5.45, lead(5.45) + 0.36)])
    deck.line([(1.45, trail(1.45) - 0.95), (5.5, trail(5.5) - 0.42)])
    for x in (2.55, 3.9):
        deck.line([(x, trail(x) - (0.95 - (x - 1.45) * 0.13)), (x, trail(x))])
    for x in (2.2, 3.1, 4.0, 4.8):
        deck.line([(x, lead(x) + 0.55), (x, trail(x) - 0.8)], SEAM, 0.8)
    deck.line([(1.5, 9.2), (4.9, 10.3)], SEAM, 0.8)
    deck.fill([(5.5, lead(5.5)), (5.73, lead(5.73)), (5.73, 11.4), (5.5, 11.47)], PALE)
    # Tailplanes.
    deck.line([(1.35, 13.1), (3.5, 14.98)], PALE, 2.6)
    deck.line([(1.9, 13.6), (2.1, 15.3), (3.55, 15.65)], SEAM)
    # Nose cone, with the toothed joint stealth jets have.
    deck.line(zigzag(-0.5, 0.5, 1.75, 5, 0.14), both=False)
    deck.fill([(0, 0), (0.12, 0.35), (-0.12, 0.35)], SOOT, both=False)
    # Engine bays, scorched towards the back.
    deck.line([(0.08, 9.3), (0.08, 13.7)])
    deck.line([(0.98, 6.3), (0.98, 13.3)])
    for along in (9.3, 10.6, 11.8):
        deck.line(zigzag(0.1, 0.96, along, 4, 0.10))
    deck.line(zigzag(-1.2, 1.2, 13.0, 9, 0.12), both=False)
    deck.fill([(0.06, 13.25), (1.2, 13.25), (1.2, 14.4), (0.06, 14.4)], SOOT)
# On top: walkway lines, air doors, the refuelling door, the marking on the left wing.
top.line([(0.0, 6.2), (0.0, 13.0)], SEAM, both=False)
top.line([(0.5, 6.4), (0.62, 9.0)], SEAM)
top.fill([(0.62, 6.55), (0.92, 6.55), (0.92, 7.05), (0.62, 7.05)], SOOT)
top.line([(-0.2, 7.3), (0, 7.05), (0.2, 7.3), (0.2, 7.9), (0, 8.1), (-0.2, 7.9), (-0.2, 7.3)], both=False)
top.line([(0.42, 1.7), (0.52, 6.0)], SEAM)
star_and_bar(256 - 3.55 * T, 12 + 9.75 * T, 17)
# Below: weapon bays with toothed doors, wheel doors, the marking under the right wing.
for a, b in ((0.06, 0.72), (0.74, 1.12)):
    bottom.line([(a, 6.2), (a, 9.0)])
    bottom.line([(b, 6.2), (b, 9.0)])
    for along in (6.2, 9.0):
        bottom.line(zigzag(a, b, along, 3, 0.12))
bottom.line([(-0.3, 3.4), (0.3, 3.4), (0.3, 4.6), (-0.3, 4.6), (-0.3, 3.4)], both=False)
bottom.line([(0.72, 9.15), (1.22, 9.15), (1.22, 10.5), (0.72, 10.5), (0.72, 9.15)])
star_and_bar(768 - 3.55 * T, 12 + 9.75 * T, 17)

# The wings and tailplanes, laid out straight: across is root to tip, down is front to back, in the
# rectangles that `surface` in src/model.rs takes them from.
drawn = np.asarray(sheet)
flat = drawn.copy()
for deck in (top, bottom):
    for (x0, f0, b0), (x1, f1, b1), (a0, l0, a1, l1) in (
        ((1.30, 6.10, 12.75), (5.73, 10.10, 11.40), (1.60, 6.10, 6.00, 12.70)),
        ((1.15, 12.60, 15.20), (3.74, 14.90, 15.90), (1.60, 12.95, 4.20, 15.90)),
    ):
        for s in (1, -1):
            u, v = np.meshgrid(np.arange(int((a1 - a0) * T * K) + 1), np.arange(int((l1 - l0) * T * K) + 1))
            t, c = u / u.max(), v / v.max()
            front, back = f0 + (f1 - f0) * t, b0 + (b1 - b0) * t
            x, y = deck.p(s * (x0 + (x1 - x0) * t), front + (back - front) * c)
            tx, ty = deck.p(s * (a0 + (a1 - a0) * t), l0 + (l1 - l0) * c)
            i = lambda n: np.clip(np.round(n).astype(int), 0, N - 1)
            flat[i(ty), i(tx)] = drawn[i(y), i(x)]
sheet = Image.fromarray(flat)
d = ImageDraw.Draw(sheet)

# The sides: nose to the left on one, to the right on the other.
for y, flip in ((740, False), (830, True)):
    X = lambda a: ((684 - a * T) if flip else (12 + a * T)) * K
    Y = lambda up: (y - up * T) * K
    ln = lambda pts, c=LINE, w=1.2: d.line([(X(a), Y(u)) for a, u in pts], fill=c, width=round(w * K))
    ln([(0, 0), (4.8, 0)], SEAM)
    ln([(1.75, 0.4), (1.85, 0.13), (1.75, -0.13), (1.85, -0.4)])
    ln([(5.3, -0.05), (13.5, -0.05)], SEAM)
    for a in (6.6, 8.4, 10.2, 11.9):
        ln([(a, 0.7), (a + 0.1, 0), (a, -0.7)], SEAM)
    d.rectangle([min(X(13.3), X(15)), Y(0.6), max(X(13.3), X(15)), Y(-0.6)], fill=SOOT)
    star_and_bar(X(5.95) / K, Y(-0.33) / K, 9)

# The fins: a pale tip, the code, the rudder's line. The left one's nose is to the left.
for x0, flip in ((700, False), (860, True)):
    X = lambda t: (x0 + (150 * (1 - t) if flip else 150 * t)) * K
    Y = lambda t: (700 + 170 * t) * K
    d.rectangle([min(X(0), X(1)), Y(0), max(X(0), X(1)), Y(0.05)], fill=PALE)
    d.line([(X(0.72), Y(0.05)), (X(0.72), Y(0.95))], fill=LINE, width=round(1.5 * K))
    d.line([(X(0.04), Y(0.05)), (X(0.04), Y(1))], fill=PALE, width=6 * K)
    for text, size, at in (("ED", 44, 0.20), ("001", 24, 0.50)):
        f = font(size)
        w = d.textlength(text, font=f)
        d.text((X(0.40) - w / 2, Y(at)), text, font=f, fill=(62, 67, 76))
    for t in (0.75, 0.9):
        d.line([(X(0.05), Y(t)), (X(0.95), Y(t))], fill=SEAM, width=K)

sheet = sheet.resize((1024, 1024), Image.LANCZOS)
d = ImageDraw.Draw(sheet)
# Plain swatches: dark, metal, white, and the canopy's gold with a streak of sky.
for box, c in (((690, 890, 750, 950), (32, 35, 40)), ((750, 890, 810, 950), (150, 154, 160)), ((810, 890, 870, 950), (255, 255, 255))):
    d.rectangle(box, fill=c)
g = np.linspace(0, 1, 80)[:, None]
gold = np.array([238, 196, 108]) * (1 - g) + np.array([128, 88, 36]) * g
gold = np.repeat(gold[:, None], 150, 1)
gold[14:22] = gold[14:22] * 0.5 + 125
sheet.paste(Image.fromarray(gold.clip(0, 255).astype("uint8")), (866, 886))
(A / "entity").mkdir(parents=True, exist_ok=True)
# The game takes no texture taller than 512; the model reads the sheet by fractions, so it fits.
sheet = sheet.resize((1024, 512), Image.BOX).convert("RGBA")
sheet.save(A / "entity/fighter.png", optimize=True)

# The item: the jet from above, nose to the top right.
S = 32 * 16
icon = Image.new("RGBA", (S, S))
q = ImageDraw.Draw(icon)


def shape(pts, color, both=True):
    for s in (1, -1) if both else (1,):
        q.polygon([(S / 2 + s * a * S / 17, S * 0.03 + b * S / 17) for a, b in pts], fill=color)


for grow, c in ((0.38, (28, 33, 42)), (0, None)):
    e = grow
    shape([(1.0, 5.6 - 2 * e), (5.73 + e, 9.9 - e), (5.73 + e, 11.6 + e), (1.0, 12.9 + e)], c or (150, 158, 170))
    shape([(0.9, 12.3 - e), (3.8 + e, 14.7 - e), (3.8 + e, 15.9 + e), (0.9, 15.0 + e)], c or (128, 136, 150))
    shape([(0, -e), (0.45 + e, 1.2 - e), (0.95 + e, 4.6 - e), (1.45 + e, 5.4 - e), (1.45 + e, 13.9 + e), (0, 13.9 + e)], c or (182, 189, 198))
shape([(5.0, 9.45), (5.73, 10.1), (5.73, 11.4), (5.0, 11.65)], (206, 211, 217))
shape([(1.3, 10.4), (2.3, 11.9), (2.2, 13.7), (1.3, 13.4)], (96, 104, 118))
shape([(0, 2.9), (0.5, 3.5), (0.5, 5.4), (0, 6.2)], (240, 184, 72))
shape([(0.15, 13.9), (1.2, 13.9), (0.9, 15.0), (0.4, 15.0)], (255, 150, 44))
icon = icon.rotate(-45, Image.BICUBIC).resize((32, 32), Image.BOX)
px = np.asarray(icon).copy()
px[..., 3] = np.where(px[..., 3] > 110, 255, 0)
(A / "item").mkdir(exist_ok=True)
Image.fromarray(px).save(A / "item/fighter.png", optimize=True)
