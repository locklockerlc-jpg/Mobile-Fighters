"""Makes every sound of the mod from noise and sine waves; no recording is read in.
Run from the mod's folder: python3 tools/sounds.py (needs numpy and ffmpeg)"""
import json, pathlib, subprocess
import numpy as np

R = 44100
OUT = pathlib.Path("assets/mobile_fighters")
rng = np.random.default_rng(7)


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


def spin(s, *layers):
    """Noise that joins up with itself, in stereo: (low, high, tilt, how loud, how wide 0..1)."""
    out = np.zeros((2, int(R * s)))
    for lo, hi, tilt, loud, wide in layers:
        mid, side = band(s, lo, hi, tilt), band(s, lo, hi, tilt)
        out += loud * np.stack([mid + wide * side, mid - wide * side])
    return out


def drift(s, lo, hi, by):
    """A slow, uneven swell about 1 that joins up with itself."""
    return 1 + by * band(s, lo, hi)


def steady(s, f, wander=0.0):
    """A tone that joins up with itself, wandering a little."""
    x = np.arange(int(R * s)) / R
    return np.sin(2 * np.pi * round(f * s) / s * x + wander * band(s, 0.4, 5))


def crackle(x, k):
    """The tearing edge of a jet: its peaks stand up and its troughs do not."""
    x = x / np.abs(x).max()
    y = np.exp(k * x)
    return (y - y.mean()) / np.abs(y - y.mean()).max()


def roar(s):
    x = spin(s, (45, 170, 0.6, 1.0, 0.25), (170, 700, 0.5, 0.95, 0.4), (700, 2600, 0.7, 0.45, 0.6))
    return drive(x / np.abs(x).max() * drift(s, 0.4, 4, 0.14), 2.6)


def whine(s):
    """The turbine: a few blade tones, not quite steady, in a hiss of air."""
    out = np.zeros((2, int(R * s)))
    for f, loud in ((1180, 1.0), (1187, 0.6), (1765, 0.5), (2360, 0.34), (3540, 0.16)):
        out += loud * np.stack([steady(s, f, 1.2), steady(s, f, 1.2)])
    air = spin(s, (900, 5200, 0.4, 1.0, 0.7))
    return out / np.abs(out).max() * drift(s, 0.4, 3, 0.2) * 0.6 + air / np.abs(air).max() * 0.55


def burner(s):
    x = spin(s, (40, 200, 0.5, 1.0, 0.2), (200, 900, 0.35, 1.0, 0.35), (900, 5000, 0.6, 0.5, 0.6))
    x = np.stack([crackle(c, 2.4) for c in x])
    return drive(x * drift(s, 3, 22, 0.22), 2.8)


def rushing(s):
    x = spin(s, (260, 1400, 0.4, 1.0, 0.7), (1400, 6500, 0.7, 0.6, 0.9))
    return x / np.abs(x).max() * drift(s, 0.3, 2.5, 0.3)


def gun(s):
    """A hundred rounds a second, no two quite alike, over the barrels' whirr."""
    n = int(R * s)
    hits = np.zeros(n)
    for i in range(round(100 * s)):
        hits[int((i / 100 + rng.normal(0, 0.0004)) * R) % n] += 0.75 + 0.5 * rng.random()
    one = np.zeros(n)
    shot = band(0.06, 90, 5200, 0.35) * fall(0.06, 70, 0.0006) + tone(0.06, 210, 90) * fall(0.06, 60, 0.0006)
    one[: len(shot)] = shot
    x = np.fft.irfft(np.fft.rfft(hits) * np.fft.rfft(one), n)
    x = drive(x / np.abs(x).max(), 3.2) + 0.16 * steady(s, 400, 0.4) + 0.12 * band(s, 500, 4500, 0.4)
    side = band(s, 900, 6000, 0.4) * 0.10
    return np.stack([x + side, x - side])


def verb(x, long, wet, lo=120, hi=2600):
    """The echo of open land after it."""
    tail = band(long, lo, hi, 0.5) * fall(long, 5.5 / long, 0.03)
    n = len(x) + len(tail)
    echo = np.fft.irfft(np.fft.rfft(x, n) * np.fft.rfft(tail, n), n)
    return np.concatenate([x, np.zeros(len(tail))]) + wet * echo / np.abs(echo).max() * np.abs(x).max()


def boom(s, deep, rate):
    """A blast: the crack goes first, then the body, and the rumble rolls on."""
    x = tone(s, deep * 1.6, deep * 0.5) * fall(s, rate * 1.3) * 0.9
    for lo, hi, loud, fast in ((25, 80, 0.8, 0.6), (80, 220, 1.0, 1.0), (220, 700, 1.3, 1.4), (700, 2200, 1.0, 2.4), (2200, 9000, 0.7, 6.0)):
        x = x + loud * band(s, lo, hi, 0.3) * fall(s, rate * fast, 0.0015)
    return hush(drive(x, 2.4), 0.0006, s * 0.3)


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


def beeps(total, freq, on, gap):
    n = int(total / (on + gap))
    one = hush(np.sign(tone(on, freq)) * 0.35 + tone(on, freq) * 0.65, 0.004, 0.006)
    return at(total, *[(i * (on + gap), one) for i in range(n)])


def whoosh(s, lo, hi, attack, rate):
    return band(s, lo, hi, 0.3) * fall(s, rate, attack)


def horn(s, *notes):
    """A cockpit tone: rounded, not a buzzer."""
    return sum(tone(s, f) + 0.3 * tone(s, 2 * f) + 0.14 * tone(s, 3 * f) for f in notes)


def master(x, push):
    """For a phone's speaker, which plays little below 300 Hz: what is up there comes forward, and
    the whole is pressed until it is loud. `push` 0 leaves a sound alone."""
    if push == 0:
        return x
    x = np.atleast_2d(x)
    n = x.shape[1]
    f = np.fft.rfftfreq(n, 1 / R)
    shelf = 0.22 + 0.78 / (1 + (260 / np.maximum(f, 1)) ** 2)
    x = np.fft.irfft(np.fft.rfft(x) * shelf * (1 + 0.9 * np.exp(-(np.log(np.maximum(f, 1) / 1300) ** 2) / 1.6)), n)
    return drive(x / np.abs(x).max(), push)


# How hard each is pressed; the rest are clear as they are.
PUSH = {"cockpit_roar": 1.4, "cockpit_burner": 2.2, "cockpit_gun": 1.8, "engine": 1.6, "afterburner": 2.2, "gun": 1.8, "afterburner_ignite": 3.0,
        "cannon_impact": 2.5, "impact": 3.0, "missile_launch": 3.0, "flare_dispense": 2.5, "ejection_seat_fire": 3.0, "sonic_boom": 3.5,
        "catastrophic_explosion": 4.5, "explosion_far": 3.5, "landing_gear": 2.0, "weapon_bay_open": 2.0, "parachute_open": 2.0}
rise = np.linspace(0, 1, int(R * 3.2))
light = lambda s: whoosh(s, 60, 700, 0.05, 1.7) + 0.7 * whoosh(s, 700, 4200, 0.03, 3.2)
burst = lambda: drive(np.concatenate([gun(0.3)[0], np.zeros(int(R * 0.3))]) * np.concatenate([np.ones(int(R * 0.3)), np.zeros(int(R * 0.3))]), 1.2)
SOUNDS = {
    # name: (sound, how far it carries in blocks)
    # The jet this player sits in, all round them.
    "cockpit_roar": (roar(5), 16),
    "cockpit_whine": (whine(5), 16),
    "cockpit_burner": (burner(5), 16),
    "cockpit_wind": (rushing(5), 16),
    "cockpit_gun": (gun(1), 16),
    # Any other's, from where it is.
    "engine": ((roar(4) + 0.5 * whine(4)).mean(0), 192),
    "afterburner": (burner(4).mean(0), 256),
    "gun": (gun(1).mean(0), 192),
    "engine_start": (hush(tone(3.2, 120, 1180) * 0.32 * rise + tone(3.2, 180, 1765) * 0.15 * rise + band(3.2, 80, 2400, 0.5) * rise**1.4, 0.05, 0.5), 96),
    "afterburner_ignite": (verb(hush(boom(1.8, 75, 4) * 0.9 + at(1.8, (0.03, drive(light(1.75), 1.6))), 0.001, 0.5), 0.8, 0.25), 192),
    "cannon_empty": (clank(0.12, [2100, 3300], 55), 16),
    "cannon_impact": (verb(clank(0.3, [620, 1480, 2550], 22) + boom(0.3, 120, 18) * 0.8, 0.4, 0.2), 96),
    "impact": (verb(clank(0.6, [180, 410, 760], 10) + boom(0.6, 80, 9) + 0.6 * debris(0.6, 0.05, 14), 0.5, 0.2), 48),
    "missile_launch": (verb(at(2.4, (0, boom(0.6, 110, 9) * 0.8), (0.03, drive(whoosh(2.3, 140, 1100, 0.04, 1.5) + 0.8 * whoosh(2.3, 1100, 6500, 0.03, 2.8), 2.0))), 1.0, 0.25), 192),
    "weapon_bay_open": (at(0.7, (0, whoosh(0.5, 200, 1400, 0.1, 6) * 0.6), (0.42, clank(0.25, [260, 540], 24))), 48),
    "weapon_select": (at(0.13, (0, hush(horn(0.05, 1050), 0.004, 0.02)), (0.06, hush(horn(0.06, 1575), 0.004, 0.03))), 16),
    "flare_dispense": (verb(at(1.0, *[(i * 0.09, boom(0.25, 160, 22) * 0.7 + whoosh(0.25, 900, 8000, 0.01, 12) * 0.5) for i in range(5)], (0.05, whoosh(0.9, 1200, 9000, 0.05, 4) * 0.4)), 0.5, 0.2), 96),
    "landing_gear": (at(1.5, (0, hush(tone(1.2, 190, 240) * 0.25 + band(1.2, 200, 1400, 0.5) * 0.5, 0.1, 0.1)), (1.15, clank(0.35, [240, 530, 910], 14))), 32),
    "missile_warning": (at(0.44, *[(i * 0.11, hush(horn(0.08, 1320 if i % 2 else 990), 0.005, 0.015)) for i in range(4)]), 16),
    "stall_warning": (hush(horn(0.7, 440, 554) * (0.75 + 0.25 * np.sign(tone(0.7, 9))), 0.01, 0.05), 16),
    "ejection_seat_fire": (verb(at(1.4, (0, boom(0.7, 130, 7)), (0.04, drive(whoosh(1.3, 200, 5000, 0.02, 3), 1.8))), 0.8, 0.25), 96),
    "parachute_open": (at(0.9, (0, whoosh(0.35, 300, 3000, 0.2, 3) * 0.6), (0.3, band(0.6, 90, 1800, 0.5) * fall(0.6, 9))), 48),
    "sonic_boom": (verb(at(2.4, (0, boom(2.0, 60, 4)), (0.13, boom(2.2, 52, 3.2))), 2.2, 0.45, 60, 1500), 384),
    "catastrophic_explosion": (verb(at(3.6, (0, boom(3.4, 62, 1.9)), (0.17, boom(2.8, 80, 3) * 0.7), (0.42, boom(2.6, 55, 2.4) * 0.6)) + 0.35 * debris(3.6, 0.25, 90), 2.4, 0.35), 256),
    "explosion_far": (verb(boom(2.6, 50, 2.2), 2.6, 0.7, 60, 900), 256),
}
(OUT / "sounds").mkdir(parents=True, exist_ok=True)
index = {}
for old in (OUT / "sounds").glob("*.ogg"):
    old.unlink()
for name, (x, reach) in SOUNDS.items():
    x = np.atleast_2d(master(x, PUSH.get(name, 0)))
    x = (x / np.abs(x).max() * 0.70 * 32767).astype("<i2").T
    subprocess.run(
        ["ffmpeg", "-loglevel", "error", "-y", "-f", "s16le", "-ar", str(R), "-ac", str(x.shape[1]), "-i", "-", "-map_metadata", "-1"]
        + ["-fflags", "+bitexact", "-flags:a", "+bitexact", "-c:a", "libvorbis", "-q:a", "4", str(OUT / f"sounds/{name}.ogg")],
        input=x.tobytes(), check=True)
    index[name] = {"subtitle": f"subtitles.mobile_fighters.{name}",
                   "sounds": [{"name": f"mobile_fighters:{name}", "attenuation_distance": reach}]}
(OUT / "sounds.json").write_text(json.dumps(index, indent=2) + "\n")
print(len(index), "sounds")
