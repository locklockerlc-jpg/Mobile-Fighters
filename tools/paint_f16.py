"""Paints the F-16's skin and its item's icon. All of it is drawn here; no picture is read in.
Run from the mod's folder: python3 tools/paint_f16.py

Like the Su-57's it is drawn once from above, once from below and once from the side, in blocks across,
up and along from the nose, and each patch of the sheet takes what lies at its place. The two greys are
those of the Polish ones, soft at their edges, with the red and white squares on the fin. src/f16.rs has
the same patches and the same outlines."""
import pathlib
import numpy as np
from PIL import Image, ImageDraw, ImageFilter
from plans import PALE, R, Plan, chord, cloud, eye, flat, lay, mix, number, petals, sides

T = 72.0  # sheet pixels for a block on the body
A = pathlib.Path("assets/mobile_fighters/textures")
LIGHT, MID, DARK, BELOW = (182, 187, 197), (146, 150, 160), (108, 119, 124), (160, 167, 174)
RADOME, SEAM, FAINT, SOOT = (116, 123, 128), (92, 99, 106), (132, 139, 147), (44, 47, 51)
GLOW, WARN, WHITE = (190, 198, 142), (178, 42, 44), (236, 238, 238)

# Outlines, as in src/f16.rs: across, leading edge, trailing edge.
WING = [(0.850, 5.401, 8.950), (3.870, 7.936, 8.950)]
TAIL = [(0.880, 9.890, 11.880), (1.240, 10.200, 11.880), (1.600, 10.514, 11.880), (1.960, 10.828, 11.880), (2.150, 10.994, 11.880), (2.364, 11.180, 11.730)]
# Heights, leading edge and trailing edge, from the top down.
FIN = [(2.720, 11.430, 12.330), (2.600, 11.300, 12.290), (2.200, 10.890, 12.130), (1.800, 10.478, 11.970), (1.400, 10.066, 11.810), (1.000, 9.655, 11.650), (0.800, 9.300, 11.570), (0.640, 8.600, 11.500), (0.500, 7.700, 11.440)]
KEEL = [(-0.700, 8.660, 9.760), (-0.960, 8.810, 9.730), (-1.210, 8.960, 9.700)]
WINGS = [(622, 6, 818, 236), (822, 6, 1018, 236), (622, 240, 818, 470), (822, 240, 1018, 470)]
TAILS = [(622, 474, 768, 600), (772, 474, 918, 600), (622, 604, 768, 730), (772, 604, 918, 730)]
KEELS = [(922, 474, 1018, 600), (922, 604, 1018, 730)]
FINS = [(622, 734, 818, 886), (822, 734, 1018, 886)]


def round_off(pts, times=3):
    """The corners of a closed line cut off, again and again."""
    p = np.array(pts, float)
    for _ in range(times):
        q = np.roll(p, -1, 0)
        p = np.stack([p * 0.75 + q * 0.25, p * 0.25 + q * 0.75], 1).reshape(-1, 2)
    return [tuple(v) for v in p]


def patch(plan, pts, color, soft=0.045):
    """A field of the camouflage: round, and soft at its edge."""
    mask = Image.new("L", plan.im.size)
    ImageDraw.Draw(mask).polygon(plan.p(round_off(pts)), fill=255)
    plan.im.paste(Image.new("RGB", plan.im.size, color), mask=mask.filter(ImageFilter.GaussianBlur(soft * R)))
    plan.d = ImageDraw.Draw(plan.im)


def shade(plan, a, b, by):
    """Darkens or lightens a stretch softly: `by` gives how much for places, -1 to 1."""
    px = np.asarray(plan.im).astype(float)
    (x0, y0), (x1, y1) = [[round(v) for v in p] for p in plan.p([(a[0], b[0]), (a[1], b[1])])]
    x0, y0, x1, y1 = max(x0, 0), max(y0, 0), min(x1, px.shape[1]), min(y1, px.shape[0])
    u, v = np.meshgrid((np.arange(x0, x1) + 0.5) / R + plan.a[0], (np.arange(y0, y1) + 0.5) / R + plan.b[0])
    t = by(u, v)[..., None]
    px[y0:y1, x0:x1] = np.where(t > 0, px[y0:y1, x0:x1] + (255 - px[y0:y1, x0:x1]) * t, px[y0:y1, x0:x1] * (1 + t))
    plan.im = Image.fromarray(px.clip(0, 255).astype("uint8"))
    plan.d = ImageDraw.Draw(plan.im)


def rivets(plan, pts, color, each=0.085, r=0.012):
    for (x0, y0), (x1, y1) in zip(pts, pts[1:]):
        n = max(1, round(np.hypot(x1 - x0, y1 - y0) / each))
        for k in range(n):
            x, y = x0 + (x1 - x0) * k / n, y0 + (y1 - y0) * k / n
            plan.box((x - r, x + r), (y - r, y + r), color)


# ---------------------------------------------------------------------------------- from above
top = Plan((-4.2, 4.2), (0, 12.7), MID)
# The body is the darker of the two, and gets darker to the engine.
patch(top, [(-0.62, -0.5), (0.62, -0.5), (0.80, 3.4), (1.02, 5.0), (0.86, 6.4), (0.98, 8.2), (0.80, 9.6), (1.0, 11.0), (0.7, 13.2), (-0.7, 13.2), (-1.0, 11.0), (-0.86, 9.5), (-0.90, 8.0), (-0.72, 6.6), (-1.02, 5.2), (-0.80, 3.4)], (124, 132, 138), 0.07)
patch(top, [(-0.40, 7.6), (0.44, 7.2), (0.90, 8.4), (0.74, 9.7), (0.86, 11.6), (0.5, 13.2), (-0.5, 13.2), (-0.84, 11.4), (-0.70, 9.9), (-0.86, 8.9)], DARK, 0.09)
patch(top, [(-0.2, 4.6), (0.72, 4.9), (0.52, 5.7), (0.62, 6.5), (0.1, 6.9), (-0.50, 6.3), (-0.62, 5.3)], (136, 142, 151), 0.08)
# The left wing: light along both of its edges, and at its root.
patch(top, [(0.92, 6.05), (1.16, 5.55), (1.50, 6.30), (1.42, 7.10), (1.08, 7.55), (0.82, 7.2)], LIGHT)
patch(top, [(1.84, 6.0), (2.30, 6.4), (3.05, 7.0), (4.1, 7.8), (4.1, 8.35), (3.42, 8.28), (3.04, 7.86), (2.52, 7.36), (2.16, 6.95)], LIGHT)
patch(top, [(0.80, 8.25), (1.32, 8.32), (1.80, 8.68), (2.46, 8.70), (3.02, 8.45), (3.56, 8.34), (4.1, 8.55), (4.1, 9.2), (0.80, 9.2)], LIGHT)
# The right one: a broad band aslant over it, and less of it behind.
patch(top, [(-1.95, 6.0), (-2.62, 6.40), (-3.26, 7.18), (-3.46, 7.86), (-3.24, 8.52), (-2.84, 8.18), (-2.60, 7.84), (-2.06, 7.56), (-1.74, 7.14), (-1.78, 6.6)], LIGHT)
patch(top, [(-2.72, 8.62), (-3.30, 8.50), (-3.36, 9.2), (-2.10, 9.2), (-2.18, 8.80)], LIGHT)
patch(top, [(-0.86, 6.5), (-1.20, 6.74), (-1.36, 7.28), (-1.16, 7.72), (-1.36, 8.20), (-1.18, 8.62), (-0.80, 8.7)], LIGHT)
# The tailplanes, the left one darker.
patch(top, [(0.90, 9.6), (2.6, 9.6), (2.6, 12.2), (0.90, 12.2)], (150, 156, 166), 0.02)
patch(top, [(1.22, 10.30), (1.72, 10.52), (1.62, 11.06), (2.10, 11.42), (2.6, 11.2), (2.6, 12.1), (1.94, 11.72), (1.40, 11.62), (1.02, 11.0)], (122, 130, 140))
patch(top, [(-0.90, 9.6), (-2.6, 9.6), (-2.6, 12.2), (-0.90, 12.2)], (196, 200, 208), 0.02)
patch(top, [(-1.16, 9.9), (-1.72, 10.5), (-1.92, 11.04), (-2.02, 11.50), (-1.66, 12.1), (-1.34, 11.72), (-1.10, 11.10), (-0.96, 10.5)], (160, 164, 172))
top.box((-1.0, 1.0), (0, 1.48), RADOME)


def above(m, s):
    ln = lambda pts, c=SEAM, w=0.022: top.line(m(pts), c, w)
    # The flap ahead, the one behind, and where they end.
    lead = lambda x, k: chord(WING, x, 1) + (8.95 - chord(WING, x, 1)) * k
    ln([(1.17, lead(1.17, 0.15)), (3.80, lead(3.80, 0.15))], SEAM, 0.030)
    ln([(1.06, lead(1.06, 0.785)), (3.12, lead(3.12, 0.785)), (3.12, 8.95)], SEAM, 0.030)
    ln([(1.06, lead(1.06, 0.785)), (1.06, 8.95)], SEAM, 0.030)
    ln([(1.17, 5.67), (1.12, 7.4), (1.06, 8.95)], SEAM, 0.030)
    # Panels of the wing, their screws, and the fuel's covers.
    for x in (1.74, 2.42, 3.12):
        ln([(x, lead(x, 0.17)), (x, lead(x, 0.77))], FAINT, 0.016)
    for k in (0.33, 0.50, 0.64):
        ln([(1.20, lead(1.20, k)), (3.76, lead(3.76, k))], FAINT, 0.014)
    for k in (0.19, 0.745):
        rivets(top, m([(1.24, lead(1.24, k)), (3.76, lead(3.76, k))]), (126, 131, 140), 0.095, 0.010)
    ln([(3.60, lead(3.60, 0.1)), (3.60, 8.95)], FAINT, 0.016)
    x, y = m([(1.96, 7.62)])[0]
    top.d.ellipse([*top.p([(x - 0.07, y - 0.07)])[0], *top.p([(x + 0.07, y + 0.07)])[0]], outline=SEAM, width=2)
    # Hinges of the flaps behind, and grime that runs off them.
    for x in (1.36, 2.02, 2.70):
        top.box(sorted((s * (x - 0.035), s * (x + 0.035))), (lead(x, 0.75), lead(x, 0.82)), SEAM)
    # The tailplane's edge and its stalk.
    back = lambda x, k: chord(TAIL, x, 1) + (chord(TAIL, x, 2) - chord(TAIL, x, 1)) * k
    for k in (0.12, 0.80):
        ln([(x, back(x, k)) for x in (0.98, 1.24, 1.6, 1.96)], FAINT, 0.018)
    for x in (1.42, 1.86):
        ln([(x, back(x, 0.12)), (x, back(x, 0.80))], FAINT, 0.014)
    ln([(0.88, 9.0), (0.86, 11.6)], SEAM, 0.026)
    # The body: seams along the shoulder and across.
    ln([(0.36, 1.48), (0.46, 2.2), (0.55, 4.4), (0.60, 5.8), (0.60, 9.6), (0.52, 10.75)], FAINT, 0.018)
    ln([(0.98, 4.9), (0.60, 4.9)], FAINT, 0.018)
    ln([(1.14, 6.72), (0.0, 6.72)], FAINT, 0.018)
    ln([(1.12, 7.42), (0.0, 7.42)], FAINT, 0.018)
    ln([(1.10, 7.70), (0.0, 7.70)], FAINT, 0.014)
    ln([(0.90, 9.18), (0.10, 9.18)], FAINT, 0.018)
    ln([(0.62, 5.3), (0.26, 5.5), (0.26, 8.4)], FAINT, 0.018)
    # The brakes in the shelves' ends.
    ln([(0.56, 10.72), (0.86, 10.72)], SEAM, 0.026)
    ln([(0.72, 10.72), (0.72, 11.62)], FAINT, 0.016)


sides(above)
top.line([(-0.36, 1.48), (0.36, 1.48)], SEAM, 0.035)
# The cannon's mouth on the left, with its slots, and the soot behind it.
patch(top, [(0.50, 4.0), (0.74, 4.05), (0.80, 5.1), (0.56, 5.2)], (104, 110, 114), 0.05)
for k in range(5):
    top.box((0.64, 0.74), (4.44 + k * 0.10, 4.49 + k * 0.10), SOOT)
# A grid in the right shoulder, the filler for fuel in flight with its marks, and small covers.
for i in range(3):
    for k in range(3):
        top.box((-0.79 + i * 0.075, -0.74 + i * 0.075), (5.52 + k * 0.075, 5.57 + k * 0.075), SOOT)
top.line([(-0.16, 5.62), (0.16, 5.62), (0.16, 6.02), (0.0, 6.14), (-0.16, 6.02), (-0.16, 5.62)], PALE, 0.022)
top.line([(-0.16, 5.62), (-0.07, 5.44), (0.07, 5.44), (0.16, 5.62)], PALE, 0.018)
for x, a in ((0.36, 6.95), (-0.40, 6.95), (0.36, 7.95), (-0.36, 8.2), (0.42, 9.9), (-0.42, 9.9), (0.78, 9.7), (-0.78, 9.7), (0.62, 6.0)):
    top.line([(x - 0.06, a), (x + 0.06, a), (x + 0.06, a + 0.15), (x - 0.06, a + 0.15), (x - 0.06, a)], FAINT, 0.014)
# Arrows that say where not to step, and the lights for flying close at night.
sides(lambda m, s: top.line(m([(1.02, 5.72), (1.02, 8.75)]), (150, 156, 164), 0.018))
sides(lambda m, s: top.box(sorted((s * 3.70, s * 3.76)), (8.20, 8.52), GLOW))
# Hot metal, and what the engine has blown over what is behind it.
top.box((-0.62, 0.62), (10.74, 12.7), (104, 101, 97))
shade(top, (-0.62, 0.62), (10.74, 11.45), lambda u, v: -0.34 * np.clip((v - 10.8) / 0.55, 0, 1) + 0.06 * np.sin(u * 40))
sides(lambda m, s: top.box(sorted((s * 0.60, s * 0.90)), (10.74, 11.7), (112, 119, 125)))
top.box((-0.135, 0.135), (10.74, 12.7), (118, 127, 133))  # what stands over it at the fin's foot
shade(top, (-0.60, 0.60), (9.3, 10.74), lambda u, v: -0.24 * np.clip((v - 9.3) / 1.4, 0, 1) * np.exp(-((u / 0.42) ** 2)))
# Where the canopy sits it is dark around.
patch(top, [(0.0, 1.72), (0.30, 2.05), (0.46, 2.9), (0.47, 3.9), (0.36, 4.7), (0.12, 5.15), (-0.12, 5.15), (-0.36, 4.7), (-0.47, 3.9), (-0.46, 2.9), (-0.30, 2.05)], (74, 80, 85), 0.02)

# ---------------------------------------------------------------------------------- from below
low = Plan((-4.2, 4.2), (0, 12.7), BELOW)
low.box((-1, 1), (0, 1.48), RADOME)
low.line([(-0.5, 1.48), (0.5, 1.48)], SEAM, 0.035)


def under(m, s):
    ln = lambda pts, c=(122, 129, 136), w=0.022: low.line(m(pts), c, w)
    lead = lambda x, k: chord(WING, x, 1) + (8.95 - chord(WING, x, 1)) * k
    ln([(1.17, lead(1.17, 0.15)), (3.80, lead(3.80, 0.15))], SEAM, 0.028)
    ln([(1.06, lead(1.06, 0.785)), (3.12, lead(3.12, 0.785)), (3.12, 8.95)], SEAM, 0.028)
    ln([(1.06, lead(1.06, 0.785)), (1.06, 8.95)], SEAM, 0.028)
    # Shingles of covers all over the wing.
    for n, x in enumerate((1.45, 1.80, 2.15, 2.50, 2.85, 3.20, 3.55)):
        ln([(x, lead(x, 0.17)), (x, lead(x, 0.77))], (138, 145, 152), 0.014)
        for k in (0.30, 0.45, 0.60):
            ln([(x, lead(x, k + 0.05 * (n % 2))), (x + 0.35, lead(x + 0.35, k + 0.05 * (n % 2)))], (138, 145, 152), 0.014)
    ln([(1.17, 5.67), (1.12, 7.4), (1.06, 8.95)], SEAM, 0.028)
    # The bay of the nose wheel and those of the big ones.
    ln([(0.0, 3.92), (0.20, 3.92), (0.20, 4.98), (0.0, 4.98)], SEAM, 0.030)
    ln([(0.18, 6.36), (0.60, 6.36), (0.62, 7.78), (0.18, 7.78), (0.18, 6.36)], SEAM, 0.030)
    for a in (5.4, 6.1, 8.1, 8.95, 9.8):
        ln([(0.0, a), (0.64, a)], (138, 145, 152), 0.016)
    ln([(0.40, 8.1), (0.40, 10.6)], (138, 145, 152), 0.016)
    ln([(0.34, 1.9), (0.42, 3.4)], (138, 145, 152), 0.016)
    ln([(0.0, 2.3), (0.40, 2.3)], (138, 145, 152), 0.016)
    ln([(1.02, 10.28), (2.30, 11.36)], (138, 145, 152), 0.016)
    ln([(0.88, 9.0), (0.86, 11.6)], SEAM, 0.024)
    ln([(0.64, 9.0), (0.90, 9.0)], (138, 145, 152), 0.016)
    ln([(0.56, 10.72), (0.86, 10.72)], SEAM, 0.026)
    rivets(low, m([(0.30, 5.2), (0.30, 6.2)]), (136, 143, 150))
    rivets(low, m([(0.52, 8.2), (0.52, 10.5)]), (136, 143, 150))
    low.box(sorted((s * 0.42, s * 0.52)), (5.62, 5.80), SOOT)
    for k in range(3):
        low.box(sorted((s * 0.30, s * 0.38)), (8.36 + k * 0.10, 8.41 + k * 0.10), SOOT)
    low.box(sorted((s * 3.70, s * 3.76)), (8.20, 8.52), GLOW)


sides(under)
# The tailplanes' front edges show dark from below.
sides(lambda m, s: low.fill(m([(0.88, 9.89), (1.96, 10.83), (2.36, 11.18), (2.36, 11.32), (1.0, 10.16)]), MID))
low.line([(0.0, 5.0), (0.0, 6.3)], (138, 145, 152), 0.016)
low.box((-0.07, 0.07), (8.44, 8.60), SOOT)
low.line([(0.0, 9.5), (0.0, 10.7)], SEAM, 0.045)  # the hook
low.box((-0.62, 0.62), (10.74, 12.7), (104, 101, 97))
shade(low, (-0.62, 0.62), (10.74, 11.45), lambda u, v: -0.34 * np.clip((v - 10.8) / 0.55, 0, 1) + 0.06 * np.sin(u * 40))
sides(lambda m, s: low.box(sorted((s * 0.60, s * 0.90)), (10.74, 11.7), (150, 157, 163)))
shade(low, (-0.62, 0.62), (6.4, 10.74), lambda u, v: -0.17 * np.clip((v - 6.4) / 2.0, 0, 1) * np.exp(-((u / 0.30) ** 2)) * (0.7 + 0.3 * np.sin(u * 60)))

# -------------------------------------------------------------------------------- from the side
side = Plan((0, 12.7), (-0.95, 1.0), (146, 154, 160))  # along to the right, height down
patch(side, [(3.2, -1.3), (13.2, -1.3), (13.2, -0.30), (9.6, -0.16), (8.2, -0.26), (6.9, -0.12), (5.4, -0.22), (4.4, -0.42)], (126, 135, 141), 0.06)
patch(side, [(1.2, 0.04), (3.5, 0.08), (5.2, 0.14), (7.2, 0.10), (9.0, 0.16), (13.2, 0.10), (13.2, 1.4), (1.2, 1.4)], (164, 171, 177), 0.05)
side.box((0, 1.48), (-1.2, 1.2), RADOME)
side.line([(1.48, -1.2), (1.48, 1.2)], SEAM, 0.035)
seam = lambda pts, c=SEAM, w=0.018: side.line(pts, c, w)
for pts in ([(1.48, 0.08), (3.5, 0.08)], [(2.10, -0.2), (2.10, 0.4)], [(2.78, -0.25), (2.78, 0.38)], [(3.36, -0.3), (3.36, 0.38)], [(4.30, -0.5), (4.30, -0.05)], [(5.10, -0.6), (5.10, -0.05)],
            [(4.72, 0.10), (4.72, 0.86)], [(5.50, 0.06), (5.50, 0.86)], [(6.40, 0.02), (6.40, 0.86)], [(7.42, -0.5), (7.42, 0.86)], [(8.20, 0.10), (8.20, 0.86)], [(9.00, -0.5), (9.00, 0.82)], [(9.86, -0.5), (9.86, 0.76)],
            [(4.0, 0.46), (6.4, 0.46)], [(7.42, 0.40), (10.7, 0.36)], [(5.5, -0.34), (9.0, -0.34)], [(9.0, -0.30), (10.7, -0.26)]):
    seam(pts, (100, 107, 113), 0.016)
seam([(6.22, 0.88), (6.22, 0.30), (7.86, 0.30), (7.86, 0.88)], SEAM, 0.026)
rivets(side, [(1.6, 0.14), (3.4, 0.14)], (108, 115, 121))
rivets(side, [(3.9, 0.52), (6.1, 0.52)], (118, 125, 131))
rivets(side, [(8.0, 0.46), (10.6, 0.42)], (118, 125, 131))
# Lights for flying close at night, on the nose and by the tail.
side.box((2.08, 2.54), (-0.17, -0.11), GLOW)
side.box((9.30, 9.80), (-0.16, -0.10), GLOW)
# A warning at the intake, one at the seat, and small covers.
side.fill([(3.74, 0.42), (3.98, 0.34), (3.98, 0.50)], WARN)
side.box((4.02, 4.34), (0.395, 0.44), WARN)
side.fill([(3.22, -0.10), (3.36, -0.10), (3.29, -0.21)], WARN)
side.box((3.42, 3.60), (-0.175, -0.135), (206, 176, 60))
for a, h in ((2.46, 0.20), (3.04, 0.24), (4.62, 0.66), (6.0, 0.62), (8.5, 0.62), (9.4, 0.12), (10.2, 0.02)):
    seam([(a, h), (a + 0.16, h), (a + 0.16, h + 0.09), (a, h + 0.09), (a, h)], (100, 107, 113), 0.013)
side.box((1.60, 1.66), (0.04, 0.10), SOOT)
side.box((5.74, 6.02), (0.10, 0.17), SOOT)
side.box((8.62, 8.84), (0.04, 0.10), SOOT)
side.box((10.74, 12.7), (-0.56, 1.2), (104, 101, 97))
shade(side, (10.74, 11.45), (-0.56, 1.0), lambda u, v: -0.34 * np.clip((u - 10.8) / 0.55, 0, 1) + 0.06 * np.sin(v * 40))
shade(side, (7.2, 10.74), (-0.95, 1.0), lambda u, v: -0.20 * np.clip((u - 7.2) / 3.4, 0, 1) * np.exp(-(((v - 0.62) / 0.24) ** 2)))
# Only the left one has the cannon.
left = Plan(side.a, side.b, 0)
left.im.paste(side.im)
patch(left, [(4.02, -0.32), (5.3, -0.36), (5.3, -0.12), (4.02, -0.12)], (98, 104, 108), 0.05)
left.box((3.96, 4.24), (-0.27, -0.17), SOOT)

# ------------------------------------------------------------------- the fin, and those underneath
fin = Plan((7.6, 12.4), (0, 2.24), (146, 155, 161))  # along to the right, down from the tip
tall = lambda h: 2.72 - h
patch(fin, [(9.2, 1.3), (10.4, 1.1), (11.1, 0.72), (11.6, 0.9), (11.2, 1.5), (11.5, 2.5), (8.0, 2.6)], (160, 168, 174), 0.06)
patch(fin, [(11.2, -0.2), (12.7, -0.2), (12.7, 0.62), (12.1, 0.44), (11.7, 0.66), (11.0, 0.52)], (128, 137, 144), 0.06)
hinge = [(f + (b - f) * 0.72, 2.72 - h) for h, f, b in FIN[1:6]]
fin.line(hinge, (70, 78, 83), 0.045)
fin.line([hinge[0], (12.32, 0.12)], (70, 78, 83), 0.03)
fin.line([hinge[-1], (11.65, 1.72)], (70, 78, 83), 0.03)
fin.line([(f + 0.10, 2.72 - h) for h, f, b in FIN[:7]], (176, 182, 188), 0.045)
for h in (0.52, 1.30, 1.72):
    f, b = chord([(-c[0], *c[1:]) for c in FIN], -tall(h), 1), chord([(-c[0], *c[1:]) for c in FIN], -tall(h), 2)
    fin.line([(f + 0.05, h), (f + (b - f) * 0.71, h)], (100, 108, 114), 0.016)
    rivets(fin, [(f + 0.1, h + 0.04), (f + (b - f) * 0.68, h + 0.04)], (106, 114, 120))
fin.box((11.42, 11.90), (0.26, 0.31), GLOW)
# The housing at its foot is painted with it.
fin.line([(9.6, 1.86), (12.4, 1.80)], (100, 108, 114), 0.018)


def squares(x, y, r):
    """Poland's: four of them, white and red, each with an edge of the other."""
    for i in (0, 1):
        for k in (0, 1):
            a, b = (WHITE, WARN) if i == k else (WARN, WHITE)
            u, v = (x - r, x) if i == 0 else (x, x + r), (y - r, y) if k == 0 else (y, y + r)
            e = r * 0.24
            fin.box((u[0] - e * (i == 0), u[1] + e * (i == 1)), (v[0] - e * (k == 0), v[1] + e * (k == 1)), b)
            fin.box(u, v, a)


squares(11.17, 0.86, 0.235)
# Its number reads right on either side: with the nose to the left, and to the right.
nif = Plan(fin.a, fin.b, 0)
nif.im.paste(fin.im)
for plan, turn in ((fin, False), (nif, True)):
    tag = number("4016", 0.23, (74, 82, 88), (140, 149, 155))
    at = [round(v) for v in fin.p([(10.72, 1.42)])[0]]
    at[0] -= tag.width // 2
    if turn:
        tag = tag.transpose(Image.FLIP_LEFT_RIGHT)
    plan.im.paste(tag, at, tag)
# The red and white go the other way round there, so that white is first again.
squares_at = [round(v) for v in (*fin.p([(11.17 - 0.30, 0.86 - 0.30)])[0], *fin.p([(11.17 + 0.30, 0.86 + 0.30)])[0])]
nif.im.paste(nif.im.crop(squares_at).transpose(Image.FLIP_LEFT_RIGHT), squares_at[:2])
keel = Plan((8.5, 9.9), (0, 0.6), (166, 172, 178))
keel.line([(8.98, 0.0), (9.22, 0.52)], (124, 131, 138), 0.018)
keel.line([(8.6, 0.06), (9.8, 0.06)], (124, 131, 138), 0.018)
keel.line([(8.66 + 0.02, 0), (8.98, 0.51)], (120, 127, 134), 0.035)

# -------------------------------------------------------------------------------- onto the sheet
sheet = np.zeros((512, 1024, 3)) + np.array(MID)
LONG = 6 + 12.2 * T
span = lambda v: v * 12.2
lay(sheet, (4, 6, 182, LONG), lambda u, v: top.look((92 - (4 + u * 178)) / T, span(v)), 0)
lay(sheet, (184, 6, 360, LONG), lambda u, v: low.look((184 + u * 176 - 272) / T, span(v)), 0)
lay(sheet, (362, 6, 490, LONG), lambda u, v: left.look(span(v), 0.92 - (u * 128 - 2) / T), 0)
lay(sheet, (490, 6, 618, LONG), lambda u, v: side.look(span(v), (u * 128 - 2) / T - 0.80), 0)
for table, patches in ((WING, WINGS), (TAIL, TAILS)):
    for n, place in enumerate(patches):
        plan, s = (top, low)[n // 2], (1, -1)[n % 2]
        outer_first = (s > 0) == (n < 2)

        def paint(u, v):
            x = table[0][0] + (table[-1][0] - table[0][0]) * (1 - u if outer_first else u)
            f, b = chord(table, x, 1), chord(table, x, 2)
            return plan.look(s * x, f + (b - f) * v)

        lay(sheet, place, paint, 1)
for table, patches, plans in ((FIN, FINS, (fin, nif)), (KEEL, KEELS, (keel, keel))):
    rows = [(-c[0], *c[1:]) for c in table]
    for n, place in enumerate(patches):

        def paint(u, v):
            h = table[0][0] + (table[-1][0] - table[0][0]) * v
            f, b = chord(rows, -h, 1), chord(rows, -h, 2)
            return plans[n].look(f + (b - f) * (u if n == 0 else 1 - u), table[0][0] - h)

        lay(sheet, place, paint, 1)

# Wear: soft clouds of lighter and darker grey, and grime that runs back.
skin = np.zeros((512, 1024, 1))
skin[: int(LONG / 2) + 2, :] = 1
grain = cloud((512, 1024), 46, 1) * 0.6 + cloud((512, 1024), 9, 2) * 0.4
streak = np.repeat(cloud((512 // 16, 1024), 5, 3), 16, 0)
sheet += ((grain[..., None] - 0.5) * 16 + (streak[..., None] - 0.5) * 8) * skin


def glass(u, v):
    along, across = 1.93 + v * 3.09, np.abs(u - 0.5) * 2  # 0 on top, 1 at the sill
    c = mix((116, 122, 116), (34, 40, 42), across**0.9) + np.array([8, 5, -4])  # a breath of gold in it
    # The hood over the instruments, the pilot's seat, and what is dark behind it.
    inside = ((np.abs(along - 2.62) < 0.18) & (across < 0.52)) | ((np.abs(along - 3.52) < 0.17) & (across < 0.50)) | ((along > 3.98) & (across < 0.75))
    c = np.where(inside[..., None], c * 0.52, c)
    shine = np.exp(-(((u - 0.34 + (v - 0.4) * 0.12) / 0.035) ** 2)) + 0.5 * np.exp(-(((u - 0.67) / 0.02) ** 2))
    c += (shine * (along < 3.9))[..., None] * np.array([96, 106, 110])
    # One piece without a frame ahead of the arch behind the seat, and a sill of sealant.
    frame = (np.abs(along - 3.98) < 0.05) | ((across > 0.90) & (along > 2.1))
    c = np.where(frame[..., None], np.array([92.0, 99, 104]), c)
    return np.where(((along > 4.72) | (along < 1.99))[..., None], np.array([116.0, 124, 130]), c)


def slim(u, v):
    """An air to air missile, nose at the top: a white one's bands, and seams."""
    c = np.zeros((*u.shape, 3)) + np.array((158, 163, 168))
    c = np.where((v < 0.125)[..., None], np.array([196.0, 198, 196]), c)
    for a, b, k in ((0.125, 0.135, (70, 74, 80)), (0.27, 0.285, (186, 158, 52)), (0.415, 0.43, (118, 82, 56)), (0.44, 0.447, (96, 101, 108)), (0.62, 0.627, (96, 101, 108)), (0.85, 0.857, (96, 101, 108)), (0.965, 1.1, (60, 62, 66))):
        c = np.where(((v >= a) & (v < b))[..., None], np.array(k, float), c)
    return c


def fat(u, v):
    """One for the ground: olive grey, a glass eye, yellow bands."""
    c = np.zeros((*u.shape, 3)) + np.array((132, 138, 132))
    for a, b, k in ((0.0, 0.05, (40, 48, 58)), (0.05, 0.065, (92, 97, 92)), (0.215, 0.235, (196, 168, 54)), (0.255, 0.268, (196, 168, 54)), (0.40, 0.408, (88, 93, 88)), (0.80, 0.808, (88, 93, 88)), (0.97, 1.1, (52, 54, 56))):
        c = np.where(((v >= a) & (v < b))[..., None], np.array(k, float), c)
    return np.where(((np.abs(u - 0.25) < 0.10) & (np.abs(v - 0.56) < 0.018))[..., None], np.array([210.0, 212, 208]), c)


def pod(u, v):
    c = np.zeros((*u.shape, 3)) + np.array((118, 125, 129))
    c = np.where((v < 0.10)[..., None], mix((78, 98, 116), (18, 22, 28), np.clip(np.abs((u * 3) % 1 - 0.5) * 2, 0, 1)), c)
    for a in (0.10, 0.34, 0.62, 0.90):
        c = np.where((np.abs(v - a) < 0.008)[..., None], c * 0.6, c)
    return c


lay(sheet, (6, 900, 206, 1018), lambda u, v: petals(u, v, 8))
lay(sheet, (212, 900, 372, 1018), glass)
# White inside, as the real ones are, then dark.
lay(sheet, (378, 900, 506, 1018), lambda u, v: mix((206, 210, 212), (20, 22, 26), np.clip(v * 1.7, 0, 1) ** 0.7) + (np.abs((u * 10) % 1 - 0.5) < 0.04)[..., None] * -14)
for x, paint in ((512, slim), (570, fat), (628, pod)):
    lay(sheet, (x, 900, x + 54, 1018), paint, 1)
# Plain ones: dark, metal and white where the F-22's sheet has them too, then its grey and glass.
for x, c in ((690, (32, 35, 40)), (750, (150, 154, 160)), (810, (255, 255, 255)), (870, BELOW)):
    lay(sheet, (x, 890, x + 60, 950), flat(c), 0)
lay(sheet, (930, 890, 990, 950), eye, 0)
Image.fromarray(sheet.clip(0, 255).round().astype("uint8")).convert("RGBA").save(A / "entity/f16.png", optimize=True)

# ---------------------------------------------------------------- the item: from above, nose to the top right
S = 32 * 16
icon = Image.new("RGBA", (S, S))
q = ImageDraw.Draw(icon)


def shape(pts, color):
    for s in (1, -1):
        q.polygon([(S / 2 + s * a * S / 13.2, S * 0.025 + b * S / 13.2) for a, b in pts], fill=color)


for e, c in ((0.32, (24, 28, 34)), (0, None)):
    shape([(4.0 - e / 2, 6.1 - e), (4.24 + e / 2, 6.1 - e), (4.24 + e / 2, 9.2 + e), (4.0 - e / 2, 9.2 + e)], c or (226, 228, 230))
    shape([(1.0, 5.5 - 2 * e), (3.9 + e, 7.94 - e), (3.9 + e, 8.95 + e), (0.8, 8.95 + e)], c or (182, 188, 198))
    shape([(0.8, 9.8 - 2 * e), (2.36 + e, 11.18 - e), (2.36 + e, 11.73), (2.15 + e / 2, 11.88 + e), (0.8, 11.88 + e)], c or (178, 184, 194))
    shape([(0, -e), (0.42 + e, 1.5 - e), (0.85 + e, 3.8), (1.17 + e, 5.67), (1.1 + e, 8.0), (0.88 + e, 9.2), (0.88 + e, 11.5 + e), (0, 11.5 + e)], c or (134, 142, 149))
shape([(1.8, 6.6), (2.6, 7.0), (3.2, 7.9), (2.4, 8.5), (1.5, 8.3)], (142, 148, 158))
shape([(0, 5.2), (0.44, 5.6), (0.5, 11.0), (0, 11.4)], (104, 114, 120))
shape([(0, 1.9), (0.44, 2.8), (0.44, 3.9), (0, 5.1)], (118, 190, 214))
shape([(0.0, 11.3), (0.52, 11.3), (0.40, 12.5), (0, 12.8)], (255, 150, 44))
# The red and white of its fin.
q.rectangle([S / 2 - 26, S * 0.60, S / 2, S * 0.60 + 26], fill=(240, 240, 240))
q.rectangle([S / 2, S * 0.60, S / 2 + 26, S * 0.60 + 26], fill=(196, 44, 44))
icon = icon.rotate(-45, Image.BICUBIC).resize((32, 32), Image.BOX)
px = np.asarray(icon).copy()
px[..., 3] = np.where(px[..., 3] > 110, 255, 0)
Image.fromarray(px).save(A / "item/f16.png", optimize=True)
