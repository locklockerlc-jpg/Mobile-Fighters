"""Paints the Su-57's skin and its item's icon. All of it is drawn here; no picture is read in.
Run from the mod's folder: python3 tools/paint_su57.py

It is drawn once from above, once from below and once from the side, in blocks across, up and along
from the nose, and each patch of the sheet then takes what lies at its place. So the camouflage goes
on from the body to the wings. src/su57.rs has the same patches and the same outlines."""
import pathlib
import numpy as np
from PIL import Image, ImageDraw, ImageFilter, ImageFont

R = 138  # pixels for a block on the drawings
T = 46.0  # sheet pixels for a block on the body
A = pathlib.Path("assets/mobile_fighters/textures")
rng = np.random.default_rng(57)

DARK, LIGHT, BELOW = (83, 90, 98), (170, 178, 185), (178, 186, 193)
RADOME, LINE, FAINT, SOOT = (218, 222, 223), (112, 119, 127), (146, 154, 161), (46, 49, 54)
DARKLINE, PALE, RED = (60, 66, 73), (228, 231, 232), (166, 36, 40)

# Outlines, as in src/su57.rs: across, leading edge, trailing edge.
WING = [(2.30, 7.990, 13.830), (5.36, 11.580, 13.310), (5.59, 11.798, 13.270), (5.95, 12.140, 12.930)]
TAIL = [(1.90, 14.020, 15.250), (2.12, 13.520, 15.930), (2.54, 12.930, 15.860), (4.00, 14.686, 15.660), (4.22, 14.950, 15.060)]
VANE = [(0.80, 5.060, 6.090), (0.99, 5.269, 6.200), (2.20, 6.600, 6.900)]
FIN = ((11.90, 14.85), (13.70, 14.23))  # along: the root's front and back, the tip's
WINGS = [(718, 6, 866, 214), (870, 6, 1018, 214), (718, 220, 866, 428), (870, 220, 1018, 428)]
TAILS = [(718, 434, 828, 562), (832, 434, 942, 562), (718, 568, 828, 696), (832, 568, 942, 696)]
VANES = [(946, 434, 1018, 510), (946, 514, 1018, 590), (946, 594, 1018, 640), (946, 644, 1018, 690)]
FINS = [(6, 796, 128, 904), (132, 796, 254, 904), (258, 796, 380, 904), (384, 796, 506, 904)]


class Plan:
    """A drawing: a to the right, b down, in blocks."""

    def __init__(self, a, b, color):
        self.a, self.b = a, b
        self.im = Image.new("RGB", [round((v[1] - v[0]) * R) for v in (a, b)], color)
        self.d = ImageDraw.Draw(self.im)

    def p(self, pts):
        return [((x - self.a[0]) * R, (y - self.b[0]) * R) for x, y in pts]

    def fill(self, pts, color):
        self.d.polygon(self.p(pts), fill=color)

    def box(self, x, y, color):
        (x0, y0), (x1, y1) = self.p([(min(x), min(y)), (max(x), max(y))])
        if x1 - x0 >= 1 and y1 - y0 >= 1:
            self.d.rectangle([x0, y0, x1 - 1, y1 - 1], fill=color)

    def line(self, pts, color=LINE, width=0.026):
        self.d.line(self.p(pts), fill=color, width=max(1, round(width * R)), joint="curve")

    def star(self, x, y, r, color=RED, edge=PALE, up=-1):
        for q, c in ((r * 1.30, edge), (r, color)):
            self.fill([(x + (q if k % 2 == 0 else q * 0.40) * np.sin(np.pi * k / 5), y + up * (q if k % 2 == 0 else q * 0.40) * np.cos(np.pi * k / 5)) for k in range(10)], c)

    def look(self, a, b):
        px = np.asarray(self.im)
        i = lambda v, lo, n: np.clip(((v - lo) * R).astype(int), 0, n - 1)
        return px[i(b, self.b[0], px.shape[0]), i(a, self.a[0], px.shape[1])].astype(float)


def sides(draw):
    for s in (1, -1):
        draw(lambda pts: [(s * x, y) for x, y in pts], s)


def bars(plan, rows, front, back, s, each=0.095, dark=DARK, light=LIGHT, loose=1.0):
    """The camouflage: rows of dark that begin and end where `front` and `back` say, more or less, in
    steps like a coarse picture's; short bars that have come loose ahead of it, and gaps behind."""
    step = lambda v: round(v / 0.07) * 0.07
    shift = [0.0, 0.0]
    for n in range(rows):
        x = (s * n * each, s * (n + 1) * each)
        f, b = front(abs(x[0]) + each / 2), back(abs(x[0]) + each / 2)
        if f is None or b <= f:
            continue
        for k in range(2):
            if n % 2 == 0 or rng.random() < 0.45:
                shift[k] = rng.uniform(-0.42, 0.34) * loose
        f, b = step(f + shift[0]), step(b - shift[1] * 0.8)
        plan.box(x, (f, b), dark)
        if rng.random() < 0.42 * loose:
            gap, long = rng.uniform(0.10, 0.34), rng.uniform(0.22, 0.70)
            plan.box(x, (step(f - gap - long), step(f - gap)), dark)
        if rng.random() < 0.40 * loose:
            gap, long = rng.uniform(0.12, 0.42), rng.uniform(0.16, 0.50)
            plan.box(x, (step(f + gap), step(f + gap + long)), light)


def chord(table, x, k):
    return np.interp(x, [c[0] for c in table], [c[k] for c in table])


# ---------------------------------------------------------------------------------- from above
top = Plan((-6.1, 6.1), (0, 17.1), LIGHT)
edge = [(0.0, 1.70), (0.30, 1.78), (0.42, 2.7), (0.62, 5.2), (0.95, 6.5), (1.45, 7.9), (1.70, 9.0), (2.3, 9.6), (2.64, 10.0), (3.03, 10.4), (3.5, 10.9), (3.9, 11.3), (4.3, 11.85), (4.62, 12.25)]
ends = [(0.0, 14.75), (0.58, 14.75), (0.60, 14.30), (1.72, 14.30), (1.74, 15.1), (2.25, 15.0), (2.30, 13.95), (2.9, 13.85), (3.3, 13.55), (3.9, 13.15), (4.3, 12.95), (4.62, 12.75)]
for s in (1, -1):
    front = lambda x: None if x > 4.62 else np.interp(x, *zip(*edge))
    bars(top, 49, front, lambda x: np.interp(x, *zip(*ends)), s)
    # What is left of it on the sting and on the tailplanes.
    for n in range(4):
        a = rng.uniform(14.8, 15.1)
        top.box((s * n * 0.095, s * (n + 1) * 0.095), (a, a + rng.uniform(0.2, 0.7)), DARK)
    for n in range(20, 31):
        if rng.random() < 0.55:
            a = rng.uniform(13.7, 14.5)
            top.box((s * n * 0.095, s * (n + 1) * 0.095), (a, a + rng.uniform(0.25, 0.8)), DARK)
top.box((-1, 1), (0, 1.57), RADOME)


def above(m, s):
    ln = lambda pts, c=LINE, w=0.026: top.line(m(pts), c, w)
    # The leading edge's flap, the ailerons and flaps, and the lines between panels.
    ln([(2.62, 8.90), (5.30, 12.02), (5.62, 11.85)])
    ln([(5.30, 12.02), (5.30, 12.98)], FAINT)
    ln([(2.45, 13.02), (4.30, 12.86), (5.34, 12.98), (5.36, 13.31)], DARKLINE)
    ln([(4.30, 12.86), (4.32, 13.49)], DARKLINE)
    ln([(3.30, 9.75), (3.30, 12.9)], FAINT)
    ln([(4.20, 10.8), (4.20, 12.85)], FAINT)
    ln([(2.40, 9.6), (3.4, 10.3), (4.9, 12.0)], FAINT, 0.02)
    ln([(2.34, 8.0), (2.34, 13.8)], LINE)
    # The strake: its moving edge, the engine's covers and the seams across.
    ln([(0.80, 6.05), (0.99, 6.20), (2.20, 6.90)], DARKLINE, 0.035)
    ln([(0.82, 6.3), (0.95, 8.4), (0.62, 9.8), (0.62, 14.0)], DARKLINE)
    ln([(1.72, 9.6), (1.72, 14.0)], DARKLINE)
    for a in (10.3, 11.7, 12.9, 13.7):
        ln([(0.62, a), (1.72, a)], DARKLINE, 0.02)
    ln([(1.15, 7.3), (2.25, 7.3)], FAINT, 0.02)
    ln([(1.3, 8.3), (2.3, 8.3)], FAINT, 0.02)
    # Where the fins turn, hot around the nozzles.
    top.fill(m([(1.86, 12.4), (2.02, 12.4), (2.05, 14.7), (1.86, 14.7)]), DARKLINE)
    top.fill(m([(1.80, 11.62), (1.98, 11.62), (2.02, 12.02), (1.82, 12.02)]), SOOT)
    top.box((s * 0.62, s * 1.72), (13.86, 14.3), (70, 72, 76))
    # Small white marks, as on the drawing.
    for x, a in ((1.12, 11.2), (1.74, 11.62)):
        top.box((s * (x - 0.09), s * (x + 0.09)), (a - 0.03, a + 0.05), PALE)
    top.box((s * 0.22, s * 0.32), (1.70, 1.82), PALE)
    ln([(2.6, 13.2), (4.05, 14.95), (3.98, 15.5)], FAINT, 0.02)
    ln([(2.10, 14.55), (2.85, 14.55)], LINE, 0.02)
    top.star(s * 4.93, 12.35, 0.25)


sides(above)
top.line([(-0.6, 14.72), (0.6, 14.72)], DARKLINE)
top.line([(0, 5.5), (0, 14.7)], DARKLINE, 0.02)
top.line([(-0.55, 1.57), (0.55, 1.57)], LINE, 0.035)
for a in (5.78, 7.50, 9.45, 13.90):
    top.box((-0.10, 0.10), (a - 0.03, a + 0.05), PALE)
top.box((-0.08, 0.08), (15.86, 16.02), PALE)
for x, a in ((0.16, 6.15), (-0.18, 6.3), (0.30, 8.2), (-0.30, 8.2), (0.0, 12.5)):
    top.box((x - 0.05, x + 0.05), (a, a + 0.12), DARKLINE)

# ---------------------------------------------------------------------------------- from below
low = Plan((-6.1, 6.1), (0, 17.1), BELOW)
low.box((-1, 1), (0, 1.57), RADOME)
low.line([(-0.6, 1.57), (0.6, 1.57)], LINE, 0.035)


def under(m, s):
    ln = lambda pts, c=LINE, w=0.026: low.line(m(pts), c, w)
    ln([(2.62, 8.90), (5.30, 12.02), (5.62, 11.85)])
    ln([(2.45, 13.02), (4.30, 12.86), (5.34, 12.98), (5.36, 13.31)])
    ln([(4.02, 12.88), (4.02, 13.53)])
    ln([(2.40, 10.2), (4.7, 12.0)], FAINT, 0.02)
    ln([(3.30, 9.75), (3.30, 12.9)], FAINT, 0.02)
    ln([(0.80, 6.05), (0.99, 6.20), (2.20, 6.90)], LINE, 0.035)
    # The two big bays between the engines, one behind the other, the bays beside, the wheels' doors.
    ln([(0.0, 6.26), (0.50, 6.26), (0.50, 10.70), (0.0, 10.70)], LINE, 0.035)
    ln([(0.0, 10.86), (0.50, 10.86), (0.50, 14.6), (0.0, 14.6)], LINE, 0.035)
    ln([(0.0, 6.26), (0.0, 14.6)])
    ln([(0.24, 3.75), (0.24, 5.3), (0.0, 5.3)])
    ln([(0.0, 3.75), (0.24, 3.75)])
    ln([(1.44, 8.68), (1.50, 9.5), (1.52, 10.95), (1.92, 10.95), (1.92, 9.95), (2.08, 9.95), (2.06, 8.68), (1.44, 8.68)], LINE, 0.03)
    ln([(2.02, 6.95), (2.02, 8.0), (2.12, 9.6), (2.40, 11.1)])
    ln([(2.40, 7.3), (2.50, 9.0), (2.44, 11.1)])
    ln([(2.20, 6.9), (2.34, 11.1)], FAINT, 0.02)
    # Louvres under the intakes, in frames, a slot by the bays, and the soot of the nozzles.
    low.box((s * 0.80, s * 1.28), (8.20, 8.70), LINE)
    for i in range(4):
        for k in range(3):
            low.box((s * (0.825 + i * 0.113), s * (0.915 + i * 0.113)), (8.24 + k * 0.15, 8.34 + k * 0.15), SOOT)
    for k in range(4):
        low.box((s * 0.55, s * 0.63), (8.0 + k * 0.17, 8.11 + k * 0.17), SOOT)
    low.box((s * 0.17, s * 0.26), (9.28, 9.64), SOOT)
    low.box((s * 0.62, s * 1.72), (13.86, 14.3), (84, 86, 90))
    for a in (9.6, 11.2, 12.7):
        ln([(0.64, a), (1.70, a)], FAINT, 0.02)
    for x, a in ((1.74, 11.1), (1.74, 11.7), (1.74, 13.3), (1.2, 13.1), (0.3, 15.2)):
        low.box((s * (x - 0.03), s * (x + 0.03)), (a, a + 0.06), DARKLINE)
    ln([(2.6, 13.2), (4.05, 14.95), (3.98, 15.5)], FAINT, 0.02)
    low.star(s * 4.80, 12.15, 0.25)


sides(under)
low.box((-0.10, 0.10), (1.86, 2.04), PALE)
low.box((-0.08, 0.08), (15.86, 16.02), PALE)
for x, a in ((0.05, 3.30), (-0.05, 3.42)):
    low.box((x - 0.05, x + 0.05), (a, a + 0.12), SOOT)

# -------------------------------------------------------------------------------- from the side
side = Plan((0, 17.1), (-1.2, 1.2), BELOW)  # along to the right, height down
split = [(1.6, 0.10), (2.4, 0.06), (3.0, -0.06), (3.9, -0.06), (4.6, 0.02), (6.2, 0.08), (9.0, 0.12), (17.0, 0.05)]
for n in range(26):
    h = 1.2 - n * 0.085
    k = 1.68
    while k < 14.6:
        # Straight above the line and none below it: in between, bars.
        long = rng.uniform(0.18, 0.62)
        if h - 0.085 - np.interp(k, *zip(*split)) > rng.uniform(-0.13, 0.13):
            side.box((k, k + long), (-h, -h + 0.085), DARK)
        k += long
side.box((0, 1.57), (-1.2, 1.2), RADOME)
side.line([(1.57, -1.2), (1.57, 1.2)], LINE, 0.035)
for pts in ([(1.57, 0.02), (6.4, -0.05)], [(3.0, 0.27), (5.6, 0.27)], [(5.6, 0.0), (5.6, 0.5)], [(4.9, -0.1), (4.9, 0.45)], [(2.3, -0.1), (2.3, 0.5)]):
    side.line(pts, LINE, 0.022)
for pts in ([(6.9, 0.45), (13.9, 0.40)], [(8.6, 0.1), (8.6, 0.9)], [(10.9, 0.1), (10.9, 0.9)], [(12.6, 0.0), (12.6, 0.7)]):
    side.line(pts, LINE, 0.022)
side.box((13.86, 14.3), (-0.6, 0.7), (78, 80, 84))
side.box((8.0, 8.35), (0.24, 0.32), SOOT)
side.box((4.05, 4.22), (0.16, 0.21), SOOT)


def number(text, high, color, edge):
    """Text in a box of its own."""
    f = ImageFont.load_default(200)
    l, t, r, b = f.getbbox(text)
    im = Image.new("RGBA", (r - l + 24, b - t + 24))
    ImageDraw.Draw(im).text((12 - l, 12 - t), text, font=f, fill=color, stroke_width=10, stroke_fill=edge)
    return im.resize((round(im.width * high * R / im.height), round(high * R)), Image.LANCZOS)


# The fins: across is along the jet, down is height from the tip, in blocks of the fin itself.
fin = Plan((11.8, 14.95), (0, 2.06), LIGHT)
high = 2.06
for n in range(22):
    h = 1 - (n + 0.5) * 0.095 / high  # from the top down
    if h > 0.72:
        continue
    f, b = np.interp(h, [0, 0.72], [12.95, 13.72]) + rng.uniform(-0.20, 0.20), np.interp(h, [0, 0.72], [14.62, 14.12]) + rng.uniform(-0.18, 0.14)
    fin.box((f, b), (n * 0.095, (n + 1) * 0.095), DARK)
    if rng.random() < 0.35 and h > 0.1:
        g = f - rng.uniform(0.08, 0.16)
        fin.box((g - rng.uniform(0.15, 0.35), g), (n * 0.095, (n + 1) * 0.095), DARK)
    if rng.random() < 0.30:
        g = rng.uniform(f, b - 0.3)
        fin.box((g, g + rng.uniform(0.12, 0.28)), (n * 0.095, (n + 1) * 0.095), LIGHT)
lead = lambda h: 11.90 + 1.80 * h
trail = lambda h: 14.85 - 0.62 * h
fin.line([(lead(h) + 0.10, high * (1 - h)) for h in (0, 1)], PALE, 0.05)
fin.line([(trail(h) - 0.09, high * (1 - h)) for h in (0, 1)], LINE, 0.02)
fin.box((13.5, 14.4), (0, 0.13), FAINT)
fin.line([(12.5, 1.95), (14.75, 1.95)], LINE, 0.022)
fin.line([(12.9, 1.0), (14.5, 1.0)], LINE, 0.018)
fin.star(13.80, 0.92, 0.24)
# The number under it, which reads right on either side: with the nose to the left, and to the right.
nif = Plan(fin.a, fin.b, LIGHT)
nif.im.paste(fin.im)
tag = number("57", 0.44, PALE, DARKLINE)
at = [round(v) for v in fin.p([(13.80, 1.30)])[0]]
at[0] -= tag.width // 2
fin.im.paste(tag, at, tag)
tag = tag.transpose(Image.FLIP_LEFT_RIGHT)
nif.im.paste(tag, at, tag)

# -------------------------------------------------------------------------------- onto the sheet
SUB = (4, 6)
sheet = np.zeros((512, 1024, 3)) + np.array(LIGHT)


def cloud(shape, cell, seed):
    r = np.random.default_rng(seed).random((shape[0] // cell + 2, shape[1] // cell + 2)) * 255
    return np.asarray(Image.fromarray(r.astype("uint8")).resize((shape[1], shape[0]), Image.BICUBIC)).astype(float) / 255


def lay(patch, paint, margin=2):
    """`paint` gives colours for places on the patch, 0 to 1 across and down."""
    x0, y0, x1, y1 = patch
    cols = np.arange(int(x0) - margin, int(np.ceil(x1)) + margin)
    rows = np.arange(int(y0) // 2 - 1, int(np.ceil(y1 / 2)) + 1)
    cols, rows = cols[(cols >= 0) & (cols < 1024)], rows[(rows >= 0) & (rows < 512)]
    u = ((cols[:, None] + (np.arange(SUB[0]) + 0.5) / SUB[0]).ravel() - x0) / (x1 - x0)
    v = ((rows[:, None] + (np.arange(SUB[1]) + 0.5) / SUB[1]).ravel() * 2 - y0) / (y1 - y0)
    u, v = np.meshgrid(u.clip(0, 0.9999), v.clip(0, 0.9999))
    c = paint(u, v).reshape(len(rows), SUB[1], len(cols), SUB[0], 3).mean((1, 3))
    sheet[rows[0] : rows[-1] + 1, cols[0] : cols[-1] + 1] = c


LONG = 6 + 17.0 * T
span = lambda v: v * 17.0
lay((4, 6, 256, LONG), lambda u, v: top.look((130 - (4 + u * 252)) / T, span(v)), 0)
lay((260, 6, 512, LONG), lambda u, v: low.look((260 + u * 252 - 386) / T, span(v)), 0)
lay((516, 6, 612, LONG), lambda u, v: side.look(span(v), 0.98 - u * 96 / T), 0)
lay((616, 6, 714, LONG), lambda u, v: side.look(span(v), (u * 98 - 2) / T - 1.08), 0)
for table, patches in ((WING, WINGS), (TAIL, TAILS), (VANE, VANES)):
    for n, patch in enumerate(patches):
        plan, s = (top, low)[n // 2], (1, -1)[n % 2]
        outer_first = (s > 0) == (n < 2)

        def paint(u, v):
            x = table[0][0] + (table[-1][0] - table[0][0]) * (1 - u if outer_first else u)
            f, b = chord(table, x, 1), chord(table, x, 2)
            return plan.look(s * x, f + (b - f) * v)

        lay(patch, paint, 1)
for n, patch in enumerate(FINS):

    def paint(u, v):
        # The nose is to the left on the left one's outside and on the right one's inside.
        plan, t = (fin, u) if n in (0, 3) else (nif, 1 - u)
        f, b = lead(1 - v), trail(1 - v)
        return plan.look(f + (b - f) * t, v * high)

    lay(patch, paint, 1)


# Wear: soft clouds of lighter and darker grey, and grime that runs back.
skin = np.zeros((512, 1024, 1))
skin[: int(LONG / 2) + 2, :] = 1
skin[396:453, :508] = 1
grain = cloud((512, 1024), 46, 1) * 0.6 + cloud((512, 1024), 9, 2) * 0.4
streak = np.repeat(cloud((512 // 16, 1024), 5, 3), 16, 0)
sheet += ((grain[..., None] - 0.5) * 15 + (streak[..., None] - 0.5) * 7) * skin
mix = lambda a, b, t: np.array(a, float) + (np.array(b, float) - np.array(a, float)) * t[..., None]


def petals(u, v):
    along = v / 0.9
    c = mix((92, 88, 84), (58, 58, 62), np.clip(along * 1.6, 0, 1))
    c = np.where((along < 0.27)[..., None], mix((98, 101, 106), (80, 82, 86), along / 0.27), c)
    c += (np.sin(u * np.pi * 14) * 9)[..., None]
    c = np.where((np.abs((u * 14 + 0.5) % 1 - 0.5) < 0.07)[..., None], c * 0.45, c)
    for ring in (0.27, 0.40, 0.52, 0.665, 0.83):
        c = np.where((np.abs(along - ring) < 0.012)[..., None], c * 0.5, c)
    # Burnt blue and straw towards the end.
    c += np.exp(-(((along - 0.76) / 0.06) ** 2))[..., None] * np.array([-4, 2, 16]) + np.exp(-(((along - 0.90) / 0.05) ** 2))[..., None] * np.array([20, 12, -2])
    return np.where((v > 0.91)[..., None], np.array([44.0, 42, 42]), c)


def glass(u, v):
    along, across = 1.98 + v * 3.22, np.abs(u - 0.5) * 2  # 0 on top, 1 at the sill
    c = mix((104, 112, 112), (30, 36, 42), across**0.8)
    c = c * 0.92 + np.array([10, 7, 0])  # a breath of gold in it
    # The seat's headrest and the panel's hood behind it, the sky in it.
    inside = ((np.abs(along - 4.02) < 0.16) & (across < 0.55)) | ((np.abs(along - 2.72) < 0.20) & (across < 0.5))
    c = np.where(inside[..., None], c * 0.55, c)
    shine = np.exp(-(((u - 0.33 + (v - 0.4) * 0.10) / 0.035) ** 2)) + 0.5 * np.exp(-(((u - 0.68) / 0.02) ** 2))
    c += (shine * (along < 4.3))[..., None] * np.array([92, 104, 114])
    frame = (np.abs(along - 3.28) < 0.055) | (np.abs(along - 4.36) < 0.05) | ((across > 0.90) & (along < 4.4))
    c = np.where(frame[..., None], np.array([118.0, 125, 132]), c)
    return np.where((along > 4.41)[..., None], np.array(DARK, float), c)


lay((6, 910, 206, 1018), petals)
lay((212, 910, 372, 1018), glass)
lay((378, 910, 506, 1018), lambda u, v: mix((150, 157, 163), (22, 24, 28), np.clip(v * 2.2, 0, 1) ** 0.6) + (np.abs((u * 14) % 1 - 0.5) < 0.05)[..., None] * -14)
flat = lambda c: lambda u, v: np.zeros((*u.shape, 3)) + np.array(c)
# Plain ones: dark, metal and white where the F-22's sheet has them too, then its grey and glass.
for x, c in ((690, (32, 35, 40)), (750, (150, 154, 160)), (810, (255, 255, 255)), (870, LIGHT)):
    lay((x, 890, x + 60, 950), flat(c), 0)
lay((930, 890, 990, 950), lambda u, v: mix((66, 82, 96), (16, 20, 26), np.clip(np.hypot(u - 0.42, v - 0.36) * 2, 0, 1)), 0)
Image.fromarray(sheet.clip(0, 255).round().astype("uint8")).convert("RGBA").save(A / "entity/su57.png", optimize=True)

# ---------------------------------------------------------------- the item: from above, nose to the top right
S = 32 * 16
icon = Image.new("RGBA", (S, S))
q = ImageDraw.Draw(icon)


def shape(pts, color):
    for s in (1, -1):
        q.polygon([(S / 2 + s * a * S / 17, S * 0.01 + b * S / 17) for a, b in pts], fill=color)


for e, c in ((0.38, (24, 28, 34)), (0, None)):
    shape([(1.0, 6.6 - 2 * e), (2.3, 8.0 - e), (5.36 + e, 11.58 - e), (5.95 + e, 12.14), (5.95 + e, 12.93 + e), (5.4 + e, 13.3 + e), (1.0, 14.0 + e)], c or (164, 173, 181))
    shape([(1.5, 13.0 - e), (2.54, 12.9 - e), (4.22 + e, 14.9 - e), (4.0 + e, 15.66 + e), (1.9, 15.95 + e)], c or (186, 194, 200))
    shape([(0, -e), (0.45 + e, 1.5 - e), (0.80 + e, 5.0 - e), (2.2 + e, 6.6 - e), (2.6 + e, 8.4), (1.75 + e, 14.0 + e), (0, 14.0 + e)], c or (150, 159, 168))
    shape([(0, 13.5), (0.56 + e, 14.2), (0, 17.0 + e)], c or (172, 180, 187))
shape([(0, 1.7), (0.35, 1.9), (0.6, 6.0), (1.2, 9.0), (2.4, 11.3), (3.9, 12.5), (3.7, 13.0), (2.2, 13.6), (0, 14.6)], (78, 85, 94))
shape([(2.0, 11.9), (2.8, 13.7), (2.8, 14.3), (2.0, 14.8)], (128, 137, 146))
shape([(0, 2.1), (0.5, 3.0), (0.5, 4.4), (0, 5.2)], (112, 196, 226))
shape([(0.7, 14.05), (1.65, 14.05), (1.45, 15.5), (0.85, 15.5)], (255, 150, 44))
shape([(4.55, 12.2), (5.15, 12.2), (5.15, 12.8), (4.55, 12.8)], (196, 44, 44))
icon = icon.rotate(-45, Image.BICUBIC).resize((32, 32), Image.BOX)
px = np.asarray(icon).copy()
px[..., 3] = np.where(px[..., 3] > 110, 255, 0)
Image.fromarray(px).save(A / "item/su57.png", optimize=True)
