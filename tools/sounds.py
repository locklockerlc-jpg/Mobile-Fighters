"""Makes every sound of the mod from noise, pulses and sine waves; no recording is read in. Only the
cockpit's voice is spoken by CMU Flite, a free speech synthesiser.
Run from the mod's folder: python3 tools/sounds.py (needs numpy, ffmpeg and flite)"""
import json, pathlib, subprocess, tempfile, wave
import numpy as np

R = 44100
OUT = pathlib.Path("assets/mobile_fighters")
rng = np.random.default_rng(22)


# ------------------------------------------------------------------------------------ noise that
# joins up with itself: made as a spectrum, so its end runs on into its beginning.

def noise(s, curve):
    """Noise whose spectrum is `curve` of the frequency, as loud as 1 on the whole."""
    n = round(R * s)
    f = np.fft.rfftfreq(n, 1 / R)
    mag = curve(np.maximum(f, 0.05))
    mag[0] = 0
    x = np.fft.irfft(mag * np.exp(2j * np.pi * rng.random(len(f))), n)
    return x / x.std()


def hump(peak, up, down):
    """Rises to a peak by `up` powers of the frequency and falls away by `down`."""
    return lambda f: (f / peak) ** up / (1 + (f / peak) ** 2) ** ((up + down) / 2)


def between(lo, hi, steep=4):
    return lambda f: 1 / np.sqrt((1 + (lo / f) ** (2 * steep)) * (1 + (f / hi) ** (2 * steep)))


def swell(s, lo, hi, by):
    """An uneven swell about 1, never below nothing. `by` 0.3 is a stir, 1 comes in gusts."""
    x = np.exp(by * noise(s, between(lo, hi, 3)))
    return x / x.mean()


def split(x, edges):
    """`x` in bands between the `edges`, which add up to it again."""
    f = np.fft.rfftfreq(len(x), 1 / R)
    X = np.fft.rfft(x)
    left = np.ones_like(f)
    for e in edges:
        low = left / (1 + (f / e) ** 6)
        yield np.fft.irfft(X * low, len(x))
        left = left - low
    yield np.fft.irfft(X * left, len(x))


def wide(mid, side):
    return np.stack([mid + side, mid - side])


def turbulent(s, curve, stir, tear, spread=0.5):
    """A jet's stream: every band of it stirs by itself, and the higher ones come in tatters."""
    out = np.zeros((2, round(R * s)))
    for part, loud in ((noise(s, curve), 1.0), (noise(s, curve), spread)):
        y = np.zeros(round(R * s))
        for i, b in enumerate(split(part, (150, 380, 950, 2600))):
            y += b * swell(s, 1.5 + i, 7 + 6 * i, stir) * (swell(s, 18, 90 + 60 * i, tear) if i > 1 else 1)
        out += wide(y, 0 * y) * loud if loud == 1.0 else np.stack([y, -y]) * loud
    return out


def crackles(s, rate, low, high):
    """The crackle of an afterburner: shocks that jump up at once and sag away, no two alike."""
    n = round(R * s)
    x = np.zeros(n)
    for _ in range(round(rate * s)):
        long = int(R * rng.uniform(low, high))
        w = rng.lognormal(0, 0.75) * np.concatenate([np.linspace(1, -0.55, long), np.linspace(-0.55, 0, long // 2)])
        x[(rng.integers(n) + np.arange(len(w))) % n] += w
    x -= x.mean()
    return x / x.std()


def tones(s, partials, wobble):
    """Tones that waver together, as those of one shaft do. (frequency, how loud)"""
    n = round(R * s)
    x = np.arange(n) / R + wobble * noise(s, between(0.3, 4, 2))
    return sum(a * np.sin(2 * np.pi * (round(f * s) / s * x + rng.random())) for f, a in partials)


def howl(s, f, narrow, by):
    """Air over an edge: a breath of a tone that comes and goes."""
    x = noise(s, lambda q: np.exp(-((np.log(q / f) * narrow) ** 2)))
    return x * swell(s, 0.3, 2.2, by)


def forward(x, lows=0.34, mids=0.8, about=1100):
    """For a phone's speaker, which plays little below 300 Hz: what is up there comes forward."""
    x = np.atleast_2d(x)
    f = np.maximum(np.fft.rfftfreq(x.shape[1], 1 / R), 1)
    shape = (lows + (1 - lows) / (1 + (290 / f) ** 2)) * (1 + mids * np.exp(-(np.log(f / about) ** 2) / 1.3)) / np.sqrt(1 + (f / 7500) ** 6)
    return np.fft.irfft(np.fft.rfft(x) * shape, x.shape[1])


def loop(x, loud=0.17, lows=0.34, mids=0.8, about=1100, top=0.84):
    """Brought to one loudness, as a phone plays it; its tallest peaks are leant on and not cut."""
    x = forward(x, lows, mids, about)
    f = np.fft.rfftfreq(x.shape[1], 1 / R)
    heard = np.fft.irfft(np.fft.rfft(x.mean(0)) / np.sqrt(1 + (300 / np.maximum(f, 1)) ** 8), x.shape[1])
    x = x / heard.std() * loud
    return np.where(np.abs(x) > 0.6, np.sign(x) * (0.6 + (top - 0.6) * np.tanh((np.abs(x) - 0.6) / (top - 0.6))), x)


# --------------------------------------------------------------------------------- the jet's loops

def roar(s):
    """The engines: a deep stream, with the hollow note of the pipes in it."""
    x = turbulent(s, hump(240, 1.1, 1.45), 0.22, 0.28)
    pipes = howl(s, 172, 6, 0.3) + 0.7 * howl(s, 343, 7, 0.4) + 0.4 * howl(s, 520, 8, 0.4)
    return x + 0.42 * wide(pipes, 0 * pipes)


def whine(s):
    """The turbines: blades, the buzz of the fan, and a little of the air they chew."""
    blades = [(1176, 1.0), (1181, 0.55), (1762, 0.42), (2352, 0.30), (3528, 0.10)]
    buzz = [(98 * k, 0.26 * rng.random() ** 1.5) for k in range(4, 26)]
    x = tones(s, blades, 0.00012) * swell(s, 0.5, 5, 0.15) + tones(s, buzz, 0.00012)
    air = noise(s, hump(1500, 2, 2.2)) * swell(s, 2, 12, 0.2)
    side = noise(s, hump(1900, 2, 2)) * 0.22
    return wide(x + 0.38 * air, side)


def burner(s):
    """The afterburner: it tears."""
    deep = turbulent(s, hump(150, 1.2, 1.5), 0.34, 0.5, 0.4)
    torn = crackles(s, 300, 0.0016, 0.007) * swell(s, 6, 28, 0.38)
    aside = crackles(s, 160, 0.0010, 0.004)
    lows = crackles(s, 46, 0.006, 0.014) * swell(s, 3, 14, 0.3)
    return deep * 0.62 + wide(torn * 0.95 + lows * 0.75, aside * 0.30)


def wind(s):
    """Air over the canopy, in gusts."""
    x = noise(s, hump(620, 1.6, 1.5)) * swell(s, 0.4, 5, 0.32)
    sing = howl(s, 740, 14, 0.8) + 0.6 * howl(s, 1130, 16, 0.9)
    return wide(x + 0.42 * sing, 0.55 * noise(s, hump(900, 1.6, 1.4)) * swell(s, 0.4, 4, 0.35))


def rush(s):
    """Faster than sound: the engines are behind, and the air screams along the hull."""
    x = noise(s, hump(480, 2.2, 1.7)) * swell(s, 3, 17, 0.20)
    scream = tones(s, [(436, 0.7), (654, 1.0), (873, 0.55), (1308, 0.36)], 0.00045) * swell(s, 0.3, 3, 0.22)
    sing = howl(s, 655, 22, 0.5) + 0.8 * howl(s, 985, 24, 0.6) + 0.5 * howl(s, 1480, 24, 0.6)
    hum = noise(s, hump(115, 2, 2.4)) * swell(s, 5, 14, 0.5)
    return wide(0.75 * x + 0.22 * scream + 0.62 * sing + 0.75 * hum, 0.42 * noise(s, hump(1200, 2, 1.8)) * swell(s, 1, 9, 0.3))


def strain(s):
    """A hard turn: the wings buffet, and the vapour tears off them."""
    beat = 0.5 + 0.5 * tones(s, [(12, 1.0)], 0.012)
    low = noise(s, hump(165, 1.6, 1.8)) * (0.35 + beat ** 2 * 1.2) * swell(s, 2, 9, 0.3)
    torn = noise(s, hump(820, 1.8, 1.7)) * (0.45 + beat) * swell(s, 10, 40, 0.4)
    return wide(low + 0.75 * torn, 0.4 * noise(s, hump(1300, 1.8, 1.6)) * swell(s, 6, 30, 0.5))


def roll(s):
    """Tyres on the runway, and its joints."""
    n = round(R * s)
    x = noise(s, hump(130, 1.4, 1.7)) * (0.7 + 0.3 * tones(s, [(24, 1.0)], 0.001))
    bumps = np.zeros(n)
    for k in range(round(5 * s)):
        w = tone(0.09, 95, 60) * fall(0.09, 45, 0.002) + 0.4 * band(0.09, 200, 1500, 0.5) * fall(0.09, 60, 0.001)
        for later, loud in ((0.0, 1.0), (0.055, 0.7)):
            i = round((k / 5 + later) * R)
            bumps[(i + np.arange(len(w))) % n] += loud * w * (0.8 + 0.4 * rng.random())
    return wide(x + 2.2 * bumps / np.abs(bumps).max(), 0.3 * noise(s, hump(500, 1.5, 1.6)))


def seeker(s):
    """What the missile's eye hears: a growl that turns into a tone as the pitch goes up."""
    x = np.sign(tones(s, [(420, 1.0)], 0.0)) * 0.4 + tones(s, [(420, 0.8), (840, 0.35)], 0.0)
    return x * (0.72 + 0.28 * np.sign(tones(s, [(34, 1.0)], 0.0)))


def gun(s):
    """A hundred rounds a second, each a crack and a thump."""
    n = round(R * s)
    x, side = np.zeros(n), np.zeros(n)
    for i in range(round(100 * s)):
        long = 0.05
        shot = band(long, 700, 7500, 0.25) * fall(long, 190, 0.0003) * 1.1 + band(long, 120, 900, 0.3) * fall(long, 80, 0.0006)
        shot = (shot + tone(long, 190, 70) * fall(long, 70, 0.0008) * 0.7) * rng.uniform(0.75, 1.15)
        k = (round((i / 100 + rng.normal(0, 0.0006)) * R) + np.arange(len(shot))) % n
        x[k] += shot
        side[k] += shot * rng.uniform(-0.25, 0.25)
    motor = tones(s, [(310, 0.5), (620, 0.3), (1240, 0.12)], 0.0003)
    return wide(np.tanh(x * 1.1) + 0.05 * motor, side * 0.6)


# --------------------------------------------------------------------------- what is heard once

def t(s):
    return np.arange(int(R * s)) / R


def band(s, lo, hi, tilt=0.0):
    """Noise between two frequencies, `tilt` powers of frequency quieter as it rises."""
    n = int(R * s)
    f = np.fft.rfftfreq(n, 1 / R)
    mag = np.where(f > 0, np.maximum(f, 1) ** -tilt, 0) / (1 + (lo / np.maximum(f, 1e-3)) ** 6) / (1 + (f / hi) ** 6)
    x = np.fft.irfft(mag * np.exp(2j * np.pi * rng.random(len(f))), n)
    return x / np.abs(x).max()


def fall(s, rate, attack=0.003):
    x = t(s)
    return np.minimum(x / attack, 1) * np.exp(-x * rate)


def tone(s, f0, f1=None):
    f = np.linspace(f0, f0 if f1 is None else f1, int(R * s))
    return np.sin(2 * np.pi * np.cumsum(f) / R)


def at(total, *parts):
    out = np.zeros(int(R * total))
    for start, x in parts:
        i = int(R * start)
        x = x[: len(out) - i]
        out[i : i + len(x)] += x
    return out


def hush(x, a=0.01, b=0.05):
    i, j = int(R * a), int(R * b)
    x = x.copy()
    x[:i] *= np.linspace(0, 1, i)
    x[-j:] *= np.linspace(1, 0, j)
    return x


def drive(x, k):
    return np.tanh(x * k) / np.tanh(k)


def verb(x, long, wet, lo=120, hi=2600, late=0.0):
    """The echo of open land after it, from `late` on."""
    tail = band(long, lo, hi, 0.5) * fall(long, 5.5 / long, 0.03)
    tail = np.concatenate([np.zeros(int(R * late)), tail])
    n = len(x) + len(tail)
    echo = np.fft.irfft(np.fft.rfft(x, n) * np.fft.rfft(tail, n), n)
    return np.concatenate([x, np.zeros(len(tail))]) + wet * echo / np.abs(echo).max() * np.abs(x).max()


def boom(s, deep, rate):
    """A blast: the crack goes first, then the body, and the rumble rolls on."""
    x = tone(s, deep * 1.6, deep * 0.5) * fall(s, rate * 1.3) * 0.9
    for lo, hi, loud, fast in ((25, 80, 0.8, 0.6), (80, 220, 1.0, 1.0), (220, 700, 1.3, 1.4), (700, 2200, 1.0, 2.4), (2200, 9000, 0.7, 6.0)):
        x = x + loud * band(s, lo, hi, 0.3) * fall(s, rate * fast, 0.0015)
    return hush(drive(x, 2.4), 0.0006, s * 0.3)


def shock(s, long):
    """The two edges of a shock wave: up at once, down, and up again."""
    n, m = int(R * s), int(R * long)
    x = np.zeros(n)
    x[:m] = np.linspace(1, -1, m)
    f = np.fft.rfftfreq(n, 1 / R)
    return np.fft.irfft(np.fft.rfft(x) / np.sqrt(1 + (f / 5200) ** 4), n)


def debris(s, start, many):
    x = np.zeros(int(R * s))
    for _ in range(many):
        i = int(R * (start + rng.exponential(s * 0.22)))
        bit = band(0.05, 700 * (1 + rng.random() * 2), 7000, 0.2) * fall(0.05, 90, 0.0008) * rng.random() ** 2
        if i + len(bit) < len(x):
            x[i : i + len(bit)] += bit
    return x


def clank(s, notes, rate):
    return sum(tone(s, f) * fall(s, rate * (1 + i * 0.4)) / (i + 1) for i, f in enumerate(notes)) + band(s, 800, 6000) * fall(s, 60) * 0.7


def whoosh(s, lo, hi, attack, rate):
    return band(s, lo, hi, 0.3) * fall(s, rate, attack)


def horn(s, *notes):
    """A cockpit tone: rounded, not a buzzer."""
    return sum(tone(s, f) + 0.3 * tone(s, 2 * f) + 0.14 * tone(s, 3 * f) for f in notes)


def light(s):
    """Fuel catching in the pipe: a thump, and then it tears."""
    n = int(R * s)
    torn = crackles(s, 260, 0.0016, 0.008)[:n] * fall(s, 2.0, 0.05)
    return boom(s, 88, 6) * 0.9 + 0.32 * torn + 0.5 * whoosh(s, 90, 900, 0.09, 2.2)


def say(text, voice="rms", slow=1.0, radio=False):
    """The jet's own voice, or the pilot's over the radio."""
    with tempfile.NamedTemporaryFile(suffix=".wav") as f:
        subprocess.run(["flite", "-voice", voice, "--setf", f"duration_stretch={slow}", "-t", text, "-o", f.name], check=True)
        w = wave.open(f.name)
        x, r = np.frombuffer(w.readframes(w.getnframes()), "<i2").astype(float), w.getframerate()
    x = np.interp(np.arange(int(len(x) * R / r)) * r / R, np.arange(len(x)), x)
    loud = np.flatnonzero(np.abs(x) > np.abs(x).max() * 0.03)
    x = x[max(loud[0] - 400, 0) : loud[-1] + 1500]
    n = len(x)
    f = np.fft.rfftfreq(n, 1 / R)
    lo, hi = (480, 2700) if radio else (300, 5200)
    shape = 1 / np.sqrt((1 + (lo / np.maximum(f, 1)) ** 6) * (1 + (f / hi) ** 8)) * (1 + 0.9 * np.exp(-(np.log(np.maximum(f, 1) / 2100) ** 2) / 0.5))
    x = np.fft.irfft(np.fft.rfft(x) * shape, n)
    # As even as an announcement: what is soft comes up.
    level = np.sqrt(np.convolve(x**2, np.hanning(1800) / np.hanning(1800).sum(), "same"))
    x = x / (level + 0.18 * level.max())
    x = drive(x / np.abs(x).max(), 3.2 if radio else 1.6)
    if radio:
        hiss = band(n / R + 0.16, 700, 3200, 0.2) * 0.07
        x = at(len(hiss) / R, (0, hiss), (0.06, x * 0.9), (0.0, hush(horn(0.03, 1900) * 0.12, 0.002, 0.01)))
        x = np.concatenate([x, band(0.07, 900, 4000) * fall(0.07, 40) * 0.35])
    return hush(x, 0.003, 0.02)


def master(x, push):
    """What is heard once, for a phone's speaker, and pressed until it is loud. `push` 0 leaves a
    sound alone."""
    if push == 0:
        return x
    x = forward(x, 0.24, 0.9, 1300)
    return drive(x / np.abs(x).max(), push)


def fade(s, begins=0.45):
    """All of it at first, and then less and less."""
    return np.clip((1 - t(s) / s) / (1 - begins), 0, 1) ** 1.5


def slide(s):
    """Stones that go over each other: low thuds, thick at first, on a rumble."""
    n = int(R * s)
    x = band(s, 34, 420, 0.9) * 0.55
    for _ in range(int(s * 26)):
        i = int(rng.random() ** 1.5 * n * 0.86)
        hit = boom(0.5, 60 + 90 * rng.random(), 9 + 8 * rng.random()) * (0.25 + 0.75 * rng.random())
        hit = hit[: n - i]
        x[i : i + len(hit)] += hit
    x += band(s, 300, 2600, 0.7) * 0.22
    return hush(x * fade(s), 0.12, 0.2)


# How hard each is pressed; the rest are clear as they are.
PUSH = {"afterburner_ignite": 2.4, "cannon_impact": 2.5, "impact": 3.0, "missile_launch": 3.0, "flare_dispense": 2.5, "ejection_seat_fire": 3.0,
        "sonic_boom": 2.6, "catastrophic_explosion": 4.0, "explosion_far": 3.5, "landing_gear": 2.0, "weapon_bay_open": 2.0, "parachute_open": 2.0, "touchdown": 1.6,
        "missile_hit": 3.8, "collapse": 2.8}
rise = np.linspace(0, 1, int(R * 3.2))
whoops = hush(tone(0.30, 420, 1050) + 0.3 * tone(0.30, 840, 2100), 0.01, 0.03) * 0.55
chirp = lambda s, f: (tones(s, [(f, 1.0), (f * 1.52, 0.6), (f * 2.1, 0.35)], 0.0009)[: int(R * s)] * 0.5 + band(s, 900, 4200, 0.3)) * fall(s, 16, 0.006)
SOUNDS = {
    # name: (sound, how far it carries in blocks)
    # The jet this player sits in, all round them.
    "cockpit_roar": (loop(roar(6), 0.15), 16),
    "cockpit_whine": (loop(whine(5), 0.13, mids=0), 16),
    "cockpit_burner": (loop(burner(6), 0.17, 0.22, 1.1, 900), 16),
    "cockpit_wind": (loop(wind(6), 0.16, mids=0.2), 16),
    "cockpit_rush": (loop(rush(6), 0.17, mids=0.3), 16),
    "cockpit_strain": (loop(strain(4), 0.15), 16),
    "cockpit_roll": (loop(roll(3), 0.12, 0.25, 0.8, 700), 16),
    "cockpit_seek": (loop(seeker(1), 0.12, mids=0), 16),
    "cockpit_gun": (loop(gun(1.5), 0.21, 0.20, 1.2, 1300), 16),
    # Any other's, from where it is.
    "engine": (loop((roar(5) / roar(5).std() + 0.4 * whine(5)).mean(0), 0.17), 384),
    "afterburner": (loop(burner(5).mean(0), 0.18, 0.22, 1.1, 900), 512),
    "gun": (loop(gun(1.5).mean(0), 0.21, 0.20, 1.2, 1300), 256),
    "engine_start": (hush(tone(3.2, 120, 1180) * 0.32 * rise + tone(3.2, 180, 1765) * 0.15 * rise + band(3.2, 80, 1500, 0.5) * rise**1.4 * 0.8, 0.05, 0.5), 96),
    "afterburner_ignite": (verb(hush(light(2.0), 0.001, 0.6), 0.9, 0.22), 192),
    "cannon_empty": (clank(0.12, [2100, 3300], 55), 16),
    "cannon_impact": (verb(clank(0.3, [620, 1480, 2550], 22) + boom(0.3, 120, 18) * 0.8, 0.4, 0.2), 96),
    "impact": (verb(clank(0.6, [180, 410, 760], 10) + boom(0.6, 80, 9) + 0.6 * debris(0.6, 0.05, 14), 0.5, 0.2), 48),
    "missile_launch": (verb(at(2.4, (0, boom(0.6, 110, 9) * 0.8), (0.03, drive(whoosh(2.3, 140, 1100, 0.04, 1.5) + 0.5 * whoosh(2.3, 1100, 5200, 0.03, 2.8), 2.0)), (0.05, 0.25 * crackles(2.0, 200, 0.001, 0.005) * fall(2.0, 2.0, 0.03))), 1.0, 0.25), 192),
    "weapon_bay_open": (at(0.7, (0, whoosh(0.5, 200, 1400, 0.1, 6) * 0.6), (0.42, clank(0.25, [260, 540], 24))), 48),
    "weapon_select": (at(0.13, (0, hush(horn(0.05, 1050), 0.004, 0.02)), (0.06, hush(horn(0.06, 1575), 0.004, 0.03))), 16),
    "flare_dispense": (verb(at(1.0, *[(i * 0.09, boom(0.25, 160, 22) * 0.7 + whoosh(0.25, 900, 8000, 0.01, 12) * 0.5) for i in range(5)], (0.05, whoosh(0.9, 1200, 7000, 0.05, 4) * 0.4)), 0.5, 0.2), 96),
    "landing_gear": (at(1.5, (0, hush(tone(1.2, 190, 240) * 0.25 + band(1.2, 200, 1400, 0.5) * 0.5, 0.1, 0.1)), (1.15, clank(0.35, [240, 530, 910], 14))), 32),
    "touchdown": (at(0.9, (0, chirp(0.30, 780)), (0.07, chirp(0.34, 690) * 0.8), (0.0, boom(0.5, 85, 12) * 0.8)), 64),
    "missile_warning": (at(0.44, *[(i * 0.11, hush(horn(0.08, 1320 if i % 2 else 990), 0.005, 0.015)) for i in range(4)]), 16),
    "stall_warning": (hush(horn(0.7, 440, 554) * (0.75 + 0.25 * np.sign(tone(0.7, 9))), 0.01, 0.05), 16),
    "ejection_seat_fire": (verb(at(1.4, (0, boom(0.7, 130, 7)), (0.04, drive(whoosh(1.3, 200, 5000, 0.02, 3), 1.8))), 0.8, 0.25), 96),
    "parachute_open": (at(0.9, (0, whoosh(0.35, 300, 3000, 0.2, 3) * 0.6), (0.3, band(0.6, 90, 1800, 0.5) * fall(0.6, 9))), 48),
    # Two cracks, nose and tail, and the land gives them back.
    "sonic_boom": (verb(at(2.4, (0, boom(1.6, 62, 5) * 0.9), (0, shock(0.5, 0.010)), (0.115, shock(0.5, 0.012) * 0.9), (0.115, boom(2.0, 54, 4) * 0.8)), 2.4, 0.42, 60, 1300, 0.12), 384),
    "catastrophic_explosion": (verb(at(3.8, (0, shock(0.4, 0.008) * 0.8), (0, boom(3.4, 62, 1.9)), (0.17, boom(2.8, 80, 3) * 0.7), (0.42, boom(2.6, 55, 2.4) * 0.6)) + 0.35 * debris(3.8, 0.25, 90), 2.8, 0.38, 80, 1800, 0.1), 256),
    "explosion_far": (verb(boom(2.6, 50, 2.2), 2.6, 0.7, 60, 900), 256),
    # The jet speaks, and its pilot.
    "voice_pull_up": (at(1.32, (0, whoops), (0.40, say("Pull up!"))), 16),
    "voice_missile": (say("Missile! Missile!"), 16),
    "voice_stall": (say("Stall! Stall!"), 16),
    "voice_eject": (say("Eject! Eject!"), 16),
    "voice_mach_1": (say("Mach one."), 16),
    "voice_mach_2": (say("Mach two."), 16),
    "voice_fox_two": (say("Fox two!", radio=True), 16),
    "voice_splash": (say("Splash one!", radio=True), 16),
    # A missile goes off: a hard crack, the thump of it in the ground, and what it throws up. Then a
    # building comes down: it groans, and a long slide of stones goes over into dust.
    "missile_hit": (verb(at(3.2, (0, shock(0.35, 0.006) * 1.1), (0.004, boom(2.8, 58, 2.6)), (0.09, boom(1.6, 92, 4.5) * 0.6)) + 0.45 * debris(3.2, 0.20, 70), 2.2, 0.34, 70, 2200, 0.08), 20),
    "collapse": (verb(slide(4.6) + 0.55 * debris(4.6, 0.10, 210) * fade(4.6), 1.6, 0.26, 60, 1800), 20),
    # For one that is let go at the ground.
    "voice_rifle": (say("Rifle!", radio=True), 16),
}
(OUT / "sounds").mkdir(parents=True, exist_ok=True)
index = {}
for old in (OUT / "sounds").glob("*.ogg"):
    old.unlink()
for name, (x, reach) in SOUNDS.items():
    x = np.atleast_2d(master(x, PUSH.get(name, 0)))
    if not (name.startswith("cockpit") or name in ("engine", "afterburner", "gun")):
        x = x / np.abs(x).max() * 0.78
    x = (np.clip(x, -0.98, 0.98) * 32767).astype("<i2").T
    subprocess.run(
        ["ffmpeg", "-loglevel", "error", "-y", "-f", "s16le", "-ar", str(R), "-ac", str(x.shape[1]), "-i", "-", "-map_metadata", "-1"]
        + ["-fflags", "+bitexact", "-flags:a", "+bitexact", "-c:a", "libvorbis", "-q:a", "4", str(OUT / f"sounds/{name}.ogg")],
        input=x.tobytes(), check=True)
    index[name] = {"subtitle": f"subtitles.mobile_fighters.{name}",
                   "sounds": [{"name": f"mobile_fighters:{name}", "attenuation_distance": reach}]}
(OUT / "sounds.json").write_text(json.dumps(index, indent=2) + "\n")
print(len(index), "sounds")
