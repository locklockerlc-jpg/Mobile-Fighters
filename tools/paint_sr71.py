"""Paints the SR-71's skin and its item's icon. All of it is drawn here; no picture is read in.
Run from the mod's folder: python3 tools/paint_sr71.py

Like the other jets' it is drawn once from above, once from below and once from the side, in blocks
across, up and along from the nose, and each patch of the sheet takes what lies at its place. The skin
of its engines is drawn unrolled. It is that dark blue grey which the real one turned to with the heat,
lighter on the flaps, with dark seams, red lines round where not to step, and corrugated wings.
src/sr71.rs has the same patches and the same outlines."""
import pathlib
import sys
import numpy as np
from PIL import Image, ImageDraw, ImageFilter, ImageFont
from plans import R, Plan, chord, cloud, flat, lay, mix, petals

A = pathlib.Path("assets/mobile_fighters/textures")
SKIN, WING, FLAPS, BELOW = (69, 70, 75), (77, 78, 83), (92, 93, 98), (84, 85, 90)
SEAM, FAINT, GROOVE, BLACK = (35, 36, 40), (50, 51, 56), (58, 59, 64), (20, 21, 24)
RED, BLUE, WHITE, STRIPE = (172, 52, 54), (38, 62, 122), (222, 223, 222), (188, 62, 48)
T, W = 36.6, 48.0  # texels for a block along the body and across it
NOSE_TO, HINGE = 27.65, 23.73

# Outlines, as in src/sr71.rs: across, leading edge, trailing edge.
INNER = [(0.360, 11.077, 26.415), (0.800, 11.949, 26.308), (1.120, 12.582, 26.231), (1.430, 13.196, 26.156), (1.680, 13.691, 26.095), (1.940, 14.206, 26.032), (2.195, 14.711, 25.970), (2.400, 15.117, 25.302), (2.600, 15.513, 24.650)]
OUTER = [(4.150, 18.379, HINGE), (4.550, 19.120, HINGE), (4.900, 19.768, HINGE), (5.200, 20.324, HINGE), (5.500, 20.879, HINGE), (5.800, 21.435, HINGE), (6.100, 21.990, HINGE), (6.350, 22.453, HINGE), (6.600, 22.916, HINGE), (6.800, 23.286, HINGE), (6.930, 23.530, HINGE), (7.030, 23.700, HINGE)]
FLAP = [(4.170, HINGE, 24.830), (4.517, HINGE, 25.310), (4.900, HINGE, 25.200), (5.500, HINGE, 25.029), (6.100, HINGE, 24.858), (6.600, HINGE, 24.710), (6.800, HINGE, 24.535), (6.930, HINGE, 24.310), (7.030, HINGE, 23.980)]
FIN = [(3.200, 22.630, 24.760), (2.900, 22.350, 24.854), (2.600, 22.070, 24.949), (2.300, 21.790, 25.043), (1.960, 21.473, 25.150), (1.620, 21.156, 25.257), (1.420, 20.969, 25.320), (1.000, 20.577, 24.560)]
ROUND = [0.0, 22.0, 44.0, 63.0, 80.0, 95.0, 105.0, 116.0, 132.0, 155.0, 180.0, 205.0, 228.0, 250.0, 270.0, 290.0, 312.0, 336.0, 360.0]
INNERS = [(6, 516, 92, 900), (96, 516, 182, 900), (186, 516, 272, 900), (276, 516, 362, 900)]
NACELLES = [(368, 516, 486, 900), (516, 516, 634, 900)]
OUTERS = [(640, 516, 748, 668), (752, 516, 860, 668), (640, 672, 748, 824), (752, 672, 860, 824)]
FLAPS_ON = [(640, 956, 692, 1018), (696, 956, 748, 1018), (752, 956, 804, 1018), (808, 956, 860, 1018)]
FINS = [(866, 516, 1018, 628), (866, 632, 1018, 744)]


# ------------------------------------------------------------------------------ what is drawn with
def soft(plan, pts, color, much, blur):
    """A shadow or a worn place: a field that is mixed in, soft at its edge."""
    mask = Image.new("L", plan.im.size)
    ImageDraw.Draw(mask).polygon(plan.p(pts), fill=round(255 * much))
    plan.im.paste(Image.new("RGB", plan.im.size, color), mask=mask.filter(ImageFilter.GaussianBlur(blur * R)))
    plan.d = ImageDraw.Draw(plan.im)


def text(words, high, color=WHITE, wide=1.0):
    """Letters in a box of their own, as the Air Force has them: upright, thick, without serifs."""
    f = ImageFont.load_default(200)
    l, t, r, b = f.getbbox(words, stroke_width=7)
    im = Image.new("RGBA", (r - l, b - t), (*color, 0))
    ImageDraw.Draw(im).text((-l, -t), words, font=f, fill=color, stroke_width=7, stroke_fill=color)
    return im.resize((max(1, round(im.width * high * R / im.height * wide)), max(1, round(high * R))), Image.LANCZOS)


def insignia(r):
    """The star in its circle, with the bars to either side, for a circle of radius `r`."""
    k = 4
    s = r * R * k
    im = Image.new("RGBA", (round(4.5 * s), round(2.2 * s)), (*BLUE, 0))
    d = ImageDraw.Draw(im)
    x, y = im.width / 2, im.height / 2
    e = 0.11 * s
    d.rectangle([x - 2.05 * s, y - 0.36 * s, x + 2.05 * s, y + 0.36 * s], fill=BLUE)
    d.rectangle([x - 2.05 * s + e, y - 0.36 * s + e, x + 2.05 * s - e, y + 0.36 * s - e], fill=WHITE)
    d.rectangle([x - 2.05 * s + e, y - 0.095 * s, x + 2.05 * s - e, y + 0.095 * s], fill=STRIPE)
    d.ellipse([x - s, y - s, x + s, y + s], fill=BLUE)
    q = [(s * (0.93 if n % 2 == 0 else 0.36) * np.sin(np.pi * n / 5), -s * (0.93 if n % 2 == 0 else 0.36) * np.cos(np.pi * n / 5)) for n in range(10)]
    d.polygon([(x + a, y + b) for a, b in q], fill=WHITE)
    return im.resize((im.width // k, im.height // k), Image.LANCZOS)


def mark(plan, im, at, turn=0, tall=1.0, flip=False):
    """Puts one on a drawing by its middle, turned to the left by so many degrees."""
    if flip:
        im = im.transpose(Image.FLIP_LEFT_RIGHT)
    if turn:
        im = im.rotate(turn, Image.BICUBIC, expand=True)
    if tall != 1.0:
        im = im.resize((round(im.width * tall), im.height), Image.LANCZOS)
    x, y = plan.p([at])[0]
    plan.im.paste(im, (round(x - im.width / 2), round(y - im.height / 2)), im)


def zigzag(plan, near, far, n, color=FAINT, width=0.024, close=True):
    """The dark wedges in its edges: a line to and fro between two others, `n` times."""
    on = lambda line, t: tuple(np.array(line[0]) + (np.array(line[1]) - np.array(line[0])) * t)
    pts = []
    for k in range(n):
        pts += [on(near, k / n), on(far, (k + 0.5) / n)]
    plan.line([*pts, on(near, 1)], color, width)
    if close:
        plan.line(list(near), color, width)


def grooves(plan, pts, each=0.068, dark=GROOVE, light=(90, 91, 96)):
    """Corrugated skin: fine waves along the jet, which gave with the heat."""
    mask = Image.new("L", plan.im.size)
    ImageDraw.Draw(mask).polygon(plan.p(pts), fill=255)
    a = (np.arange(plan.im.width) + 0.5) / R + plan.a[0]
    w = (0.5 + 0.5 * np.sin(a / each * 2 * np.pi))[:, None]
    row = np.array(dark) + (np.array(light) - np.array(dark)) * w
    lines = Image.fromarray(np.broadcast_to(row.clip(0, 255).astype("uint8"), (plan.im.height, plan.im.width, 3)).copy())
    plan.im.paste(lines, mask=mask)
    plan.d = ImageDraw.Draw(plan.im)


def louvres(plan, a, b, n, along=True):
    """A grid the engine breathes through."""
    plan.box(a, b, SEAM)
    for k in range(n):
        t = (k + 0.25) / n
        x = a[0] + (a[1] - a[0]) * t
        plan.box((x, x + (a[1] - a[0]) * 0.42 / n), (b[0] + 0.02, b[1] - 0.02), (84, 85, 88))


# ---------------------------------------------------------------------------------- from above
# As seen with the nose ahead: the left wing, whose places count up, is on the left.
top = Plan((-7.2, 7.2), (0, 27.8), SKIN)
both = lambda draw: [draw(lambda pts, s=s: [(-s * x, y) for x, y in pts], s) for s in (1, -1)]


def wings(plan, base, flaps):
    """What the wings have on both of their sides."""

    def one(m, s):
        ln = lambda pts, c=SEAM, w=0.026: plan.line(m(pts), c, w)
        plan.fill(m([(0.70, 11.70), (1.432, 13.20), (2.195, 14.715), (2.70, 15.70), (2.70, 24.6), (2.195, 25.97), (0.20, 26.45), (0.70, 23.0)]), base)
        plan.fill(m([(4.10, 18.2), (4.95, 19.86), (6.60, 22.90), (7.2, 23.6), (7.2, HINGE), (4.10, HINGE)]), base)
        # The flaps, both, and the plain band ahead of the inner one.
        plan.fill(m([(0.20, 24.45), (0.75, 24.34), (2.70, 23.84), (2.70, 24.7), (2.195, 26.1), (0.20, 26.6)]), flaps)
        plan.fill(m([(4.0, HINGE), (7.2, HINGE), (7.2, 25.5), (4.0, 25.5)]), flaps)
        # Corrugated between the spars, inside and outside.
        grooves(plan, m([(1.10, 14.10), (1.18, 14.16), (2.60, 16.72), (2.60, 23.86), (0.72, 24.34), (0.80, 20.0), (0.98, 15.4)]))
        grooves(plan, m([(4.58, 20.45), (6.34, 23.64), (4.10, 23.64), (4.10, 20.95)]))
        for a in (17.54, 18.24, 21.81):
            plan.box(sorted(x for x, _ in m([(0.60, 0), (2.62, 0)])), (a - 0.035, a + 0.035), base)
            ln([(0.80, a - 0.045), (2.60, a - 0.045)], FAINT, 0.016)
            ln([(0.80, a + 0.045), (2.60, a + 0.045)], FAINT, 0.016)
        # The wedges along the leading edges and behind the flaps.
        zigzag(plan, m([(1.14, 14.06), (2.58, 16.62)]), m([(1.52, 13.52), (2.64, 15.74)]), 9)
        zigzag(plan, m([(4.62, 20.40), (6.36, 23.60)]), m([(5.02, 20.14), (6.74, 23.30)]), 9)
        zigzag(plan, m([(0.42, 25.98), (2.16, 25.56)]), m([(0.42, 26.36), (2.16, 25.94)]), 7)
        zigzag(plan, m([(4.22, 23.80), (6.90, 23.80)]), m([(4.52, 25.24), (6.72, 24.60)]), 5, FAINT, 0.026, False)
        # The edges themselves are of darker stuff.
        for a, b in (((1.432, 13.20), (2.62, 15.56)), ((4.95, 19.86), (6.60, 22.916)), ((6.60, 22.916), (7.03, 23.70))):
            ln([a, b], (42, 43, 48), 0.07)
        ln([(0.36, 25.63), (2.195, 25.385), (2.42, 25.30)], SEAM, 0.045)
        ln([(2.42, 25.30), (2.42, 24.9)], SEAM, 0.03)
        ln([(4.15, HINGE), (7.03, HINGE)], SEAM, 0.045)
        # It is dark where they meet the body and the engines.
        soft(plan, m([(0.70, 13.6), (1.02, 14.2), (1.00, 20.0), (0.86, 24.4), (0.40, 26.3), (0.2, 26.3), (0.5, 13.6)]), BLACK, 0.55, 0.10)
        soft(plan, m([(2.46, 15.2), (2.75, 15.2), (2.75, 24.6), (2.46, 24.6)]), BLACK, 0.55, 0.08)
        soft(plan, m([(4.05, 18.4), (4.32, 18.4), (4.30, 24.9), (4.05, 24.9)]), BLACK, 0.5, 0.08)

    both(one)


wings(top, WING, FLAPS)
soft(top, [(-0.5, 0), (0.5, 0), (0.62, 3), (0.62, 24), (0.3, 27.8), (-0.3, 27.8), (-0.62, 24), (-0.62, 3)], (82, 83, 88), 0.7, 0.16)


def above(m, s):
    ln = lambda pts, c=SEAM, w=0.026: top.line(m(pts), c, w)
    # The fold between the round body and its flat edges is in the shade.
    soft(top, m([(0.60, 2.0), (0.92, 4.5), (0.98, 13.4), (0.66, 13.4), (0.66, 6.0)]), BLACK, 0.42, 0.10)
    ln([(0.12, 1.1), (0.40, 2.3), (0.44, 6.0), (0.46, 13.7)], FAINT, 0.018)
    ln([(0.46, 13.7), (0.46, 22.4), (0.40, 25.1), (0.30, 26.6)], FAINT, 0.022)
    ln([(1.02, 2.75), (1.33, 5.4), (1.35, 13.3)], FAINT, 0.020)
    ln([(0.46, 12.85), (1.44, 12.85)], FAINT, 0.022)
    # Where the left one meets the wing, and the first of the panels there.
    ln([(1.10, 13.74), (0.0, 13.74)], FAINT, 0.022)
    ln([(1.36, 13.24), (1.36, 13.74), (1.10, 14.1)], FAINT, 0.020)
    ln([(1.37, 18.24), (1.37, 21.81)], FAINT, 0.022)
    ln([(1.42, 18.28), (1.42, 18.72), (1.92, 18.72), (1.92, 19.00), (2.36, 19.00), (2.36, 18.28)], FAINT, 0.022)
    # Red round the place not to step on: the back, the wings behind, and by the engines.
    ln([(0.10, 13.74), (0.94, 13.74), (1.17, 14.30), (1.00, 15.44), (0.86, 18.5), (0.79, 22.4), (0.57, 25.05), (2.40, 24.46), (2.40, 22.70), (2.56, 22.52)], RED, 0.042)
    for t in np.linspace(0.05, 0.95, 9):
        a = 14.6 + (24.6 - 14.6) * t
        x = np.interp(a, [14.3, 15.44, 18.5, 22.4, 25.05], [1.17, 1.00, 0.86, 0.79, 0.57]) - 0.09
        top.box(sorted(v for v, _ in m([(x, 0), (x - 0.035, 0)])), (a - 0.11, a + 0.11), (128, 48, 50))
    # Worn lighter where crews walk.
    soft(top, m([(0.2, 7.5), (0.45, 7.5), (0.45, 12.5), (0.15, 12.5)]), (92, 93, 97), 0.35, 0.14)


both(above)
for a in (5.71, 7.53, 9.34, 11.05, 12.85, 22.4, 25.1, 26.6):
    x = chord([(0, 0, 0), (2.29, 0.99, 0), (5.4, 1.42, 0), (13.2, 1.43, 0), (15.0, 1.05, 0), (22.4, 0.76, 0), (25.1, 0.52, 0), (26.6, 0.30, 0)], a, 1)
    top.line([(-x, a), (x, a)], SEAM if a < 13 else FAINT, 0.026)
    soft(top, [(-x, a), (x, a), (x, a + 0.30), (-x, a + 0.30)], BLACK, 0.16, 0.08)
# The joint of the nose, and what feels the air on it.
top.box((-1.2, 1.2), (2.44, 2.70), (45, 46, 51))
for x in (-0.12, 0.0, 0.12):
    top.box((x - 0.022, x + 0.022), (2.50, 2.64), BLACK)
top.box((-0.07, 0.07), (1.20, 1.56), BLACK)
for a in (0.36, 0.62):
    top.line([(-0.6, a), (0.6, a)], FAINT, 0.022)
# The door for fuel in flight, red round it, the panel ahead of it with the window for the stars.
top.line([(-0.24, 7.80), (0.24, 7.80), (0.24, 8.90), (-0.24, 8.90), (-0.24, 7.80)], SEAM, 0.024)
top.box((-0.165, 0.165), (7.94, 8.58), BLACK)
top.box((-0.12, 0.12), (8.02, 8.50), (72, 73, 77))
top.line([(-0.20, 7.88), (0.20, 7.88), (0.20, 8.64), (-0.20, 8.64), (-0.20, 7.88)], RED, 0.040)
top.line([(-0.17, 7.80), (-0.17, 6.55), (0.17, 6.55), (0.17, 7.80)], SEAM, 0.022)
top.d.ellipse([*top.p([(-0.10, 6.76)])[0], *top.p([(0.10, 6.96)])[0]], fill=BLACK)
# The doors of the brake parachute on the back.
top.box((-0.27, 0.27), (20.16, 21.32), (40, 41, 45))
top.line([(0, 20.16), (0, 21.32)], BLACK, 0.03)
for x in (-0.16, 0.16):
    top.box((x - 0.03, x + 0.03), (20.60, 20.92), (74, 75, 80))
# Warnings by the cockpits.
both(lambda m, s: [top.box(sorted(v for v, _ in m([(x, 0), (x + 0.05, 0)])), (a, a + w), RED) for x, a, w in ((0.50, 4.46, 0.40), (0.57, 4.50, 0.32), (0.50, 3.30, 0.20))])
both(lambda m, s: [top.box(sorted(v for v, _ in m([(0.86 + k * 0.075, 0), (0.89 + k * 0.075, 0)])), (4.15, 4.15 + w), (150, 50, 52)) for k, w in enumerate((0.42, 0.36, 0.42, 0.30))] if s > 0 else None)
x, y = top.p([(0.98, 4.26)])[0]
top.d.ellipse([x - 9, y - 9, x + 9, y + 9], fill=RED)
top.line([(0.86, 4.14), (1.10, 4.14), (1.10, 4.38), (0.86, 4.38), (0.86, 4.14)], FAINT, 0.02)
# The star on the left wing, the letters on the right one, along their leading edges.
mark(top, insignia(0.42), (-5.42, 22.86), -62)
mark(top, text("USAF", 0.46), (5.36, 22.82), -118)

# ---------------------------------------------------------------------------------- from below
low = Plan((-7.2, 7.2), (0, 27.8), BELOW)
wings(low, (88, 89, 94), (99, 100, 105))


def under(m, s):
    ln = lambda pts, c=FAINT, w=0.020: low.line(m(pts), c, w)
    ln([(0.23, 2.74), (0.23, 13.6)])
    ln([(0.50, 2.74), (0.68, 6.2), (0.68, 9.8)])
    ln([(1.10, 5.0), (1.10, 13.1)])
    ln([(1.33, 5.4), (1.35, 13.3)])
    ln([(0.62, 9.8), (0.62, 13.1)])
    ln([(0.23, 13.74), (0.23, 22.4), (0.36, 25.1)])
    ln([(0.92, 13.74), (0.92, 19.4), (0.72, 24.3)])
    # The bays along the edges, with the windows of the cameras.
    ln([(1.06, 7.6), (0.72, 7.6), (0.72, 9.7), (1.06, 9.7), (1.06, 7.6)], SEAM, 0.034)
    ln([(1.06, 10.1), (0.72, 10.1), (0.72, 12.6), (1.06, 12.6), (1.06, 10.1)], SEAM, 0.034)
    for x, a, w, h in ((0.86, 6.52, 0.14, 0.26), (0.86, 9.76, 0.12, 0.28), (0.89, 11.0, 0.26, 0.42), (0.87, 12.0, 0.10, 0.24), (0.89, 12.74, 0.30, 0.42), (0.16, 14.2, 0.14, 0.30), (0.16, 15.1, 0.14, 0.30), (0.16, 17.0, 0.14, 0.30)):
        low.box(sorted(v for v, _ in m([(x - w / 2, 0), (x + w / 2, 0)])), (a, a + h), (30, 34, 42) if x > 0.5 else BLACK)
    # The bays of the wheels: one under the nose, and one on either side from the leg in to the body.
    ln([(0.0, 6.14), (0.36, 6.14), (0.36, 7.90), (0.0, 7.90)], SEAM, 0.034)
    low.fill(m([(0.72, 16.96), (2.06, 16.96), (2.06, 18.18), (0.72, 18.18)]), (88, 89, 94))
    ln([(0.04, 16.92), (0.86, 16.92), (0.86, 18.22), (0.04, 18.22), (0.04, 16.92)], SEAM, 0.030)
    ln([(0.86, 16.96), (2.08, 16.96), (2.08, 18.18), (0.86, 18.18)], SEAM, 0.034)


both(under)
for a in (5.0, 5.9, 8.4, 9.8, 11.4, 13.1, 13.74, 15.8, 19.4, 20.7, 22.4, 25.1, 26.6):
    x = chord([(0, 0, 0), (2.29, 0.99, 0), (5.4, 1.42, 0), (13.2, 1.43, 0), (14.0, 0.92, 0), (19.4, 0.92, 0), (22.4, 0.78, 0), (25.1, 0.52, 0), (26.6, 0.30, 0)], a, 1)
    low.line([(-x, a), (x, a)], FAINT, 0.022)
low.box((-1.2, 1.2), (2.44, 2.70), (42, 43, 48))
low.box((-0.10, 0.10), (7.92, 8.66), BLACK)
low.line([(0, 6.14), (0, 7.90)], SEAM, 0.03)
# Fuel seeps out of it until it is hot: stains that run back.
rng = np.random.default_rng(71)
for _ in range(46):
    x, a, long = rng.uniform(-1.9, 1.9), rng.uniform(13.4, 23.5), rng.uniform(0.5, 1.8)
    soft(low, [(x - 0.02, a), (x + 0.02, a), (x + 0.035, a + long), (x - 0.035, a + long)], (38, 37, 38), 0.55, 0.015) if rng.random() < 0.35 else low.line([(x, a), (x, a + long * 0.5)], (47, 47, 50), 0.016)

# -------------------------------------------------------------------------------- from the side
side = Plan((0, 27.8), (-1.2, 0.7), SKIN)  # along to the right, height down
soft(side, [(0, -0.2), (3, 0.05), (13, 0.05), (27, -0.2), (27.8, 0.7), (0, 0.7)], (60, 61, 66), 0.8, 0.10)
for a in (5.71, 7.53, 9.34, 11.05, 12.85, 15.8, 19.4, 22.4, 25.1, 26.6):
    side.line([(a, -1.2), (a, 0.7)], SEAM if a < 13 else FAINT, 0.026)
side.box((2.44, 2.70), (-1.2, 0.7), (45, 46, 51))
for h in (0.36, 0.17):
    side.line([(2.7, -h), (13.6, -h), (24.6, -h - 0.05)], FAINT, 0.020)
for a in (0.36, 0.62):
    side.line([(a, -1.2), (a, 0.7)], FAINT, 0.022)
# A warning at the seat, and the arrows to the handle that opens it.
side.fill([(4.42, -0.50), (4.62, -0.50), (4.52, -0.38)], RED)
for k, w in enumerate((0.40, 0.34)):
    side.box((4.40, 4.40 + w), (-0.30 + k * 0.05, -0.28 + k * 0.05), RED)
side.box((3.20, 3.42), (-0.315, -0.295), RED)
right = Plan(side.a, side.b, 0)
right.im.paste(side.im)
# The name and the star are on the round of its back, half seen from above.
STAR, NAME, HIGH = 11.42, 9.02, 0.55
for plan, flip in ((side, False), (right, True)):
    mark(plan, text("U.S. AIR FORCE", 0.265, wide=1.16), (NAME, -HIGH), flip=flip)
    mark(plan, insignia(0.30), (STAR, -HIGH), flip=flip)
bare = top.im.copy()
for s in (1, -1):
    # What reaches over the bend, drawn on up there: along the jet, its top to the middle.
    seam = 0.535
    im = insignia(0.30)
    x = seam + (0.695 - HIGH) / 0.94
    mark(top, im, (-s * x, STAR), -90 if s > 0 else 90)
for x in (-1.3, seam):
    # And no further out than to there.
    box = [round(v) for p in top.p([(x, STAR - 1), (x + 1.3 - seam, STAR + 1)]) for v in p]
    top.im.paste(bare.crop(box), box[:2])

# ---------------------------------------------------------------------------- the engines, unrolled
# To the right as far round from the top as one goes outside, a ring's points a third of a block apart,
# and down along the jet.
E = 0.33
eng = Plan((0, 18 * E), (14.45, 24.05), SKIN)
at = lambda deg: float(np.interp(deg % 360 if deg != 360 else 360, ROUND, np.arange(19))) * E
half = [(0, 0), (at(105), 0)]
soft(eng, [(0, 14), (at(44), 14), (at(44), 25), (0, 25)], (84, 85, 90), 0.6, 0.2)
soft(eng, [(at(320), 14), (18 * E, 14), (18 * E, 25), (at(320), 25)], (84, 85, 90), 0.6, 0.2)
soft(eng, [(at(116), 14), (at(250), 14), (at(250), 25), (at(116), 25)], (80, 81, 85), 0.8, 0.2)
soft(eng, [(at(250), 15.4), (at(285), 15.4), (at(285), 24.6), (at(250), 24.6)], BLACK, 0.45, 0.09)
for a in (15.05, 15.80, 16.95, 18.24, 20.02, 21.34, 22.39, 23.00, 23.40, 23.54, 23.90):
    eng.line([(0, a), (18 * E, a)], SEAM, 0.028)
    soft(eng, [(0, a), (18 * E, a), (18 * E, a + 0.16), (0, a + 0.16)], BLACK, 0.18, 0.05)
for deg, a, b in ((78, 15.8, 22.4), (126, 15.8, 22.4), (180, 16.9, 24.0), (232, 15.8, 22.4), (4, 18.3, 21.3), (300, 16.9, 22.4)):
    eng.line([(at(deg), a), (at(deg), b)], FAINT, 0.022)
eng.box((0, 18 * E), (14.4, 14.56), (92, 93, 97))
eng.box((0, 18 * E), (23.42, 23.52), (36, 36, 39))
# Grids that let the slow air off, and the doors ahead of the nozzle that let more in.
for deg in (50, 8, 330, 300):
    for a in (16.95, 17.26, 17.60):
        w = 0.17 if deg != 300 else 0.10
        louvres(eng, (at(deg) - w, at(deg) + w), (a, a + 0.24), 5)
for deg, w in ((56, 0.20), (20, 0.24), (344, 0.17), (312, 0.12)):
    louvres(eng, (at(deg) - w, at(deg) + w), (16.17, 16.45), 7)
for n in range(12):
    x = (n + 0.5) * 18 * E / 12
    eng.box((x - 0.195, x + 0.195), (22.46, 22.95), (24, 24, 26))
    eng.box((x - 0.195, x + 0.195), (22.62, 22.95), (96, 95, 94))
    eng.box((x - 0.195, x + 0.195), (22.62, 22.67), (52, 52, 53))
eng.line([(at(50), 19.60), (at(50) + 0.18, 19.60), (at(50) + 0.18, 19.84), (at(50), 19.84), (at(50), 19.60)], SEAM, 0.022)
eng.box((at(168), at(168) + 0.24), (16.3, 16.6), BLACK)
eng.box((at(196), at(196) + 0.24), (16.3, 16.6), BLACK)
for k in range(4):
    eng.box((at(160) + k * 0.16, at(160) + k * 0.16 + 0.05), (18.9, 19.1), BLACK)
# Burnt towards its end.
soft(eng, [(0, 22.9), (18 * E, 22.9), (18 * E, 25), (0, 25)], (74, 66, 60), 0.45, 0.25)
engines = []
for s in (1, -1):
    plan = Plan(eng.a, eng.b, 0)
    plan.im.paste(eng.im)
    # Read from its own side, tops to the middle. The drawing of it goes the way round outside, which
    # is to the left on the left one.
    im = text("979", 0.30, wide=1.12)
    mark(plan, im, (at(34), 18.54), 90, flip=s > 0)
    engines.append(plan)

# -------------------------------------------------------------------------------------- the fins
fin = Plan((20.4, 25.5), (0, 2.24), (72, 73, 77))  # along to the right, down from the tip
rows = [(-c[0], *c[1:]) for c in FIN]
edge = [(f, 3.2 - h) for h, f, b in FIN]
fin.fill([*edge, *[(x + 0.55, y) for x, y in edge[::-1]]], (79, 80, 84))
zigzag(fin, [(22.63 + 0.52, 0.0), (21.156 + 0.52, 1.58)], [(22.63 + 0.05, 0.0), (21.156 + 0.05, 1.58)], 6)
fin.line(edge, (42, 43, 47), 0.07)
fin.line([(24.40, 0), (24.40, 1.58)], FAINT, 0.022)
fin.line([(24.76 - 0.09, 0), (25.257 - 0.09, 1.58)], FAINT, 0.022)
fin.line([(20.9, 1.58), (25.4, 1.58)], BLACK, 0.045)
fin.line([(22.42, 1.58), (22.42, 0.86), (22.68, 0.86), (22.68, 1.58)], FAINT, 0.022)
for h in (0.55, 1.10):
    fin.line([(chord(rows, h - 3.2, 1) + 0.55, h), (24.40, h)], (48, 49, 53), 0.018)
fin.line([(23.2, 1.58), (23.2, 2.24)], FAINT, 0.022)
nif = Plan(fin.a, fin.b, 0)
nif.im.paste(fin.im)
for plan, flip in ((fin, False), (nif, True)):
    mark(plan, text("17979", 0.27, wide=1.15), (23.72, 0.84), flip=flip)

# -------------------------------------------------------------------------------- onto the sheet
sheet = np.zeros((1024, 2048, 3)) + np.array(SKIN)
along = lambda u: u * (1014 / T)
END = 6 + 1014
lay(sheet, (6, 4, END, 152), lambda u, v: top.look(-(4 + v * 148 - 78) / W, along(u)), 0)
lay(sheet, (6, 152, END, 300), lambda u, v: low.look((226 - (152 + v * 148)) / W, along(u)), 0)
lay(sheet, (6, 300, END, 392), lambda u, v: side.look(along(u), (300 + v * 92 - 302) / W - 1.16), 0)
lay(sheet, (6, 392, END, 484), lambda u, v: right.look(along(u), (392 + v * 92 - 394) / W - 1.16), 0)
for table, patches in ((INNER, INNERS), (OUTER, OUTERS), (FLAP, FLAPS_ON)):
    for n, place in enumerate(patches):
        plan, s = (top, low)[n // 2], (1, -1)[n % 2]
        outer_first = (s > 0) == (n < 2)

        def paint(u, v):
            x = table[0][0] + (table[-1][0] - table[0][0]) * (1 - u if outer_first else u)
            f, b = chord(table, x, 1), chord(table, x, 2)
            return plan.look((-s if n < 2 else s) * x, f + (b - f) * v)

        lay(sheet, place, paint, 1)
for n, place in enumerate(NACELLES):
    # The way round outside is to the left on the left one, and to the right on the right one.
    lay(sheet, place, lambda u, v: engines[n].look((1 - u if n == 0 else u) * 18 * E, 14.50 + v * 9.46), 1)
for n, place in enumerate(FINS):

    def paint(u, v):
        h = 3.2 - 2.2 * v
        f, b = chord(rows, -h, 1), chord(rows, -h, 2)
        return (fin, nif)[n].look(f + (b - f) * (u if n == 0 else 1 - u), 3.2 - h)

    lay(sheet, place, paint, 1)

# Wear: soft clouds of lighter and darker grey over all of the skin, and grime that runs back.
skin = np.zeros((1024, 2048, 1))
skin[:902] = 1
skin[902:, 1272:1728] = 1
skin[886:954, 1370:1870] = 0
grain = cloud((1024, 2048), 90, 1) * 0.55 + cloud((1024, 2048), 24, 2) * 0.3 + cloud((1024, 2048), 7, 4) * 0.15
lengthwise = np.repeat(cloud((1024, 2048 // 32), 5, 3), 32, 1)
down = np.repeat(cloud((1024 // 24 + 1, 2048), 7, 5), 24, 0)[:1024]
streak = np.where(np.arange(1024)[:, None] < 486, lengthwise, down)
sheet += ((grain[..., None] - 0.5) * 26 + (streak[..., None] - 0.5) * 9) * skin


def glass(u, v):
    """The roof over both cockpits: dark skin with six windows in it."""
    a, c = 2.72 + v * 3.98, np.abs(u - 0.5) * 2  # along, and 0 on top, 1 at the sill
    out = np.zeros((*u.shape, 3)) + np.array(SKIN, float)
    out = np.where(((a > 3.30) & (a < 5.72) & (c < 0.80))[..., None], np.array([55.0, 56, 61]), out)
    pane = mix((112, 134, 156), (26, 34, 44), np.clip((c - 0.08) / 0.55, 0, 1) ** 0.6)
    pane += (np.exp(-(((a * 0.9 + c * 0.8 - 3.22) % 1.18 - 0.5) / 0.07) ** 2) * 62)[..., None]
    ahead = (a > 2.90 + c * 0.30) & (a < 3.42) & (c > 0.07) & (c < 0.84)
    beside = (a > 3.58) & (a < 4.12 - (c - 0.27) * 0.25) & (c > 0.27) & (c < 0.66)
    behind = (a > 5.06) & (a < 5.50) & (c > 0.27) & (c < 0.60)
    frame = (a > 2.84 + c * 0.28) & (a < 3.48) & (c < 0.90) | (a > 3.52) & (a < 4.18) & (c > 0.21) & (c < 0.72) | (a > 5.00) & (a < 5.56) & (c > 0.21) & (c < 0.66)
    out = np.where(frame[..., None], np.array(BLACK, float) + 6, out)
    out = np.where((ahead | beside | behind)[..., None], pane, out)
    # Between the two canopies and at their ends, and their hinges.
    for line in (3.50, 4.42, 4.60, 5.74):
        out = np.where(((np.abs(a - line) < 0.016) & (c < 0.88))[..., None], np.array(SEAM, float), out)
    out = np.where(((np.abs(c - 0.88) < 0.018) & (a > 3.3) & (a < 5.74))[..., None], np.array(SEAM, float), out)
    return np.where(((np.abs(a - 4.51) < 0.07) & (c > 0.30) & (c < 0.42))[..., None], np.array(RED, float), out)


def spike(u, v):
    """A cone, its point at the top: smooth and bluish, with a seam and the slots that draw air in."""
    a = 12.45 + v * 3.05
    c = mix((86, 87, 97), (54, 55, 62), np.clip((a - 12.5) / 2.0, 0, 1))
    c += (np.cos(u * 2 * np.pi) * 5)[..., None]
    for line in (13.30, 14.06):
        c = np.where((np.abs(a - line) < 0.018)[..., None], c * 0.6, c)
    c = np.where(((np.abs(a - 14.42) < 0.05) & (np.abs((u * 24) % 1 - 0.5) < 0.32))[..., None], c * 0.45, c)
    return np.where((a > 14.6)[..., None], np.array([24.0, 25, 28]), c)


lay(sheet, (866, 748, 1018, 884), glass)
lay(sheet, (6, 906, 180, 1018), lambda u, v: petals(u, v, 8) * np.array([0.60, 0.58, 0.57]))
lay(sheet, (186, 906, 260, 1018), lambda u, v: mix((70, 71, 75), (15, 16, 18), np.clip(v * 1.8, 0, 1) ** 0.6))
lay(sheet, (266, 906, 340, 1018), spike)
# Plain ones: dark, metal and white where the F-22's sheet has them too, then its own skin.
for x, c in ((690, (32, 35, 40)), (750, (150, 154, 160)), (810, (255, 255, 255)), (870, SKIN)):
    lay(sheet, (x, 890, x + 60, 950), flat(c), 0)
# The game takes no picture larger than 1024 by 512, so it gets the quarters.
sheet = Image.fromarray(sheet.clip(0, 255).round().astype("uint8")).convert("RGBA")
for n in range(4):
    x, y = n % 2 * 1024, n // 2 * 512
    sheet.crop((x, y, x + 1024, y + 512)).save(A / f"entity/sr71_{n + 1}.png", optimize=True)
if len(sys.argv) > 1:
    sheet.save(sys.argv[1])  # All of it, to look at.

# ---------------------------------------------------------------- the item: from above, nose to the top right
S = 32 * 16
icon = Image.new("RGBA", (S, S))
q = ImageDraw.Draw(icon)
K = S / 22.5


def shape(pts, color):
    for s in (1, -1):
        q.polygon([(S / 2 + s * a * K, -S * 0.105 + b * K) for a, b in pts], fill=color)


for e, c in ((0.50, (14, 15, 18)), (0, None)):
    shape([(4.95, 19.7 - 2 * e), (7.03 + e, 23.6 - e), (6.7 + e, 24.8 + e), (4.4, 25.3 + e), (3.9, 19)], c or (92, 94, 101))
    shape([(1.43, 13.2 - 2 * e), (2.8, 15.8 - e), (2.7, 25.0 + e), (2.2, 26.0 + e), (0, 26.5 + e)], c or (98, 100, 107))
    shape([(3.3, 12.4 - 2 * e), (4.0 + e, 14.6 - e), (4.95 + e, 19.0), (4.35 + e, 24.9 + e), (2.45 - e, 24.9 + e), (2.5 - e, 14.6 - e)], c or (68, 70, 76))
    shape([(0, -0.6 - 2 * e), (0.75 + e, 1.6 - e), (1.45 + e, 5.0), (1.55 + e, 13.4), (0.95, 15.0), (0.85, 23.0), (0.3 + e, 27.6 + e), (0, 27.7 + e)], c or (60, 62, 68))
shape([(0, 3), (0.75, 5), (0.80, 22), (0.2, 27), (0, 27)], (78, 80, 87))
shape([(0, 3.0), (0.62, 3.8), (0.62, 5.6), (0, 6.6)], (96, 178, 214))
shape([(3.38, 14.3), (3.9, 14.6), (3.9, 15.4), (2.9, 15.4), (2.9, 14.6)], (36, 38, 42))
shape([(2.7, 24.6), (4.1, 24.6), (3.8, 26.9), (3.4, 27.8), (3.0, 26.9)], (255, 150, 44))
shape([(0.95, 15.6), (1.25, 15.6), (1.0, 24.4), (0.7, 24.4)], (196, 58, 56))
icon = icon.rotate(-45, Image.BICUBIC).resize((32, 32), Image.BOX)
px = np.asarray(icon).copy()
px[..., 3] = np.where(px[..., 3] > 110, 255, 0)
Image.fromarray(px).save(A / "item/sr71.png", optimize=True)
