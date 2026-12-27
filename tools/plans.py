"""What the painters of the jets' skins share: drawings in blocks, and how they get onto the sheet.
Only what is needed to draw; the tools/paint_*.py for each jet are run."""
import numpy as np
from PIL import Image, ImageDraw, ImageFont

R = 138  # pixels for a block on the drawings
SUB = (4, 6)  # tries for a pixel of the sheet, across and down
LINE, PALE, RED = (112, 119, 127), (228, 231, 232), (166, 36, 40)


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


def chord(table, x, k):
    return np.interp(x, [c[0] for c in table], [c[k] for c in table])


def number(text, high, color, edge):
    """Text in a box of its own."""
    f = ImageFont.load_default(200)
    l, t, r, b = f.getbbox(text)
    im = Image.new("RGBA", (r - l + 24, b - t + 24))
    ImageDraw.Draw(im).text((12 - l, 12 - t), text, font=f, fill=color, stroke_width=10, stroke_fill=edge)
    return im.resize((round(im.width * high * R / im.height), round(high * R)), Image.LANCZOS)


def cloud(shape, cell, seed):
    r = np.random.default_rng(seed).random((shape[0] // cell + 2, shape[1] // cell + 2)) * 255
    return np.asarray(Image.fromarray(r.astype("uint8")).resize((shape[1], shape[0]), Image.BICUBIC)).astype(float) / 255


def lay(sheet, patch, paint, margin=2):
    """`paint` gives colours for places on the patch, 0 to 1 across and down. A patch is given for a
    sheet of 1024 pixels across; one of more has as many more for the same."""
    wide = sheet.shape[1]
    x0, y0, x1, y1 = [v * wide / 1024 for v in patch]
    cols = np.arange(int(x0) - margin, int(np.ceil(x1)) + margin)
    rows = np.arange(int(y0) // 2 - 1, int(np.ceil(y1 / 2)) + 1)
    cols, rows = cols[(cols >= 0) & (cols < wide)], rows[(rows >= 0) & (rows < sheet.shape[0])]
    u = ((cols[:, None] + (np.arange(SUB[0]) + 0.5) / SUB[0]).ravel() - x0) / (x1 - x0)
    v = ((rows[:, None] + (np.arange(SUB[1]) + 0.5) / SUB[1]).ravel() * 2 - y0) / (y1 - y0)
    u, v = np.meshgrid(u.clip(0, 0.9999), v.clip(0, 0.9999))
    c = paint(u, v).reshape(len(rows), SUB[1], len(cols), SUB[0], 3).mean((1, 3))
    sheet[rows[0] : rows[-1] + 1, cols[0] : cols[-1] + 1] = c


mix = lambda a, b, t: np.array(a, float) + (np.array(b, float) - np.array(a, float)) * t[..., None]
flat = lambda c: lambda u, v: np.zeros((*u.shape, 3)) + np.array(c)
eye = lambda u, v: mix((66, 82, 96), (16, 20, 26), np.clip(np.hypot(u - 0.42, v - 0.36) * 2, 0, 1))


def petals(u, v, n=14):
    """Half a nozzle's petals, burnt, from its foot to its teeth."""
    along = v / 0.9
    c = mix((92, 88, 84), (58, 58, 62), np.clip(along * 1.6, 0, 1))
    c = np.where((along < 0.27)[..., None], mix((98, 101, 106), (80, 82, 86), along / 0.27), c)
    c += (np.sin(u * np.pi * n) * 9)[..., None]
    c = np.where((np.abs((u * n + 0.5) % 1 - 0.5) < 0.07)[..., None], c * 0.45, c)
    for ring in (0.27, 0.40, 0.52, 0.665, 0.83):
        c = np.where((np.abs(along - ring) < 0.012)[..., None], c * 0.5, c)
    # Burnt blue and straw towards the end.
    c += np.exp(-(((along - 0.76) / 0.06) ** 2))[..., None] * np.array([-4, 2, 16]) + np.exp(-(((along - 0.90) / 0.05) ** 2))[..., None] * np.array([20, 12, -2])
    return np.where((v > 0.91)[..., None], np.array([44.0, 42, 42]), c)
