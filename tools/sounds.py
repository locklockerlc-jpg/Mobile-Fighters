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


def engine(low, whine, rough):
    """1.25 s; one starts every second, so its ends lean over its neighbours'."""
    s = 1.25
    x = band(s, 35, low, 0.8) + 0.35 * band(s, 300, 3500, 0.5)
    x *= 1 + rough * band(s, 8, 28)
    x += whine * (tone(s, 1900) + 0.6 * tone(s, 2870)) * 0.12
    return hush(drive(x, 1.6), 0.25, 0.25)


def boom(s, deep, rate):
    x = drive(band(s, 25, 260, 0.9) * fall(s, rate) + tone(s, deep, deep * 0.45) * fall(s, rate * 1.4), 2.5)
    crack = band(s, 400, 7000, 0.3) * fall(s, 14)
    rumble = band(s, 20, 110, 0.6) * fall(s, rate * 0.5, 0.15)
    return hush(x + 0.5 * crack + 0.6 * rumble, 0.001, s * 0.3)


def clank(s, notes, rate):
    return sum(tone(s, f) * fall(s, rate * (1 + i * 0.4)) / (i + 1) for i, f in enumerate(notes)) + band(s, 800, 6000) * fall(s, 60) * 0.7


def beeps(total, freq, on, gap):
    n = int(total / (on + gap))
    one = hush(np.sign(tone(on, freq)) * 0.35 + tone(on, freq) * 0.65, 0.004, 0.006)
    return at(total, *[(i * (on + gap), one) for i in range(n)])


def whoosh(s, lo, hi, attack, rate):
    return band(s, lo, hi, 0.3) * fall(s, rate, attack)


shots = [(i * 0.021, drive(band(0.09, 60, 2600, 0.4) * fall(0.09, 45, 0.001), 3)) for i in range(5)]
wind = np.linspace(0, 1, int(R * 2.6))
SOUNDS = {
    # name: (sound, how far it carries in blocks)
    "engine_low": (engine(500, 1.0, 0.15), 112),
    "engine_high": (engine(900, 0.6, 0.35), 192),
    "afterburner_loop": (engine(1300, 0.15, 0.8), 256),
    "engine_start": (hush(tone(2.6, 140, 1900) * 0.3 * wind + band(2.6, 60, 1800, 0.6) * wind**1.5, 0.05, 0.3), 96),
    "afterburner_ignite": (hush(boom(1.6, 70, 4) * 0.8 + at(1.6, (0.05, whoosh(1.5, 60, 2500, 0.08, 2.4))), 0.002, 0.4), 192),
    "cannon_fire": (hush(at(0.2, *shots), 0.001, 0.04), 192),
    "cannon_empty": (clank(0.12, [2100, 3300], 55), 16),
    "cannon_impact": (clank(0.3, [620, 1480, 2550], 22) + boom(0.3, 120, 18) * 0.5, 96),
    "impact": (clank(0.6, [180, 410, 760], 10) + boom(0.6, 80, 9), 48),
    "missile_launch": (at(2.0, (0, boom(0.5, 110, 12) * 0.6), (0.04, whoosh(1.9, 150, 5000, 0.06, 2.2))), 192),
    "weapon_bay_open": (at(0.7, (0, whoosh(0.5, 200, 1400, 0.1, 6) * 0.6), (0.42, clank(0.25, [260, 540], 24))), 48),
    "weapon_select": (at(0.12, (0, hush(tone(0.045, 1250), 0.003, 0.01)), (0.06, hush(tone(0.05, 1700), 0.003, 0.015))), 16),
    "flare_dispense": (at(0.9, (0, boom(0.25, 150, 24) * 0.7), (0.02, whoosh(0.85, 900, 9000, 0.03, 5) * 0.7)), 96),
    "landing_gear": (at(1.5, (0, hush(tone(1.2, 95, 120) * 0.35 + band(1.2, 120, 900, 0.6) * 0.5, 0.1, 0.1)), (1.15, clank(0.35, [140, 330, 610], 14))), 32),
    "missile_warning": (beeps(0.48, 1450, 0.08, 0.04), 16),
    "stall_warning": (hush(np.sign(tone(0.7, 430)) * 0.4 + tone(0.7, 645) * 0.4, 0.01, 0.05), 16),
    "ejection_seat_fire": (at(1.3, (0, boom(0.6, 130, 9)), (0.05, whoosh(1.2, 200, 6000, 0.03, 3.5))), 96),
    "parachute_open": (at(0.9, (0, whoosh(0.35, 300, 3000, 0.2, 3) * 0.6), (0.3, band(0.6, 60, 1500, 0.6) * fall(0.6, 11))), 48),
    "sonic_boom": (at(2.4, (0, boom(2.0, 48, 4)), (0.13, boom(2.2, 44, 3.2))), 384),
    "catastrophic_explosion": (at(3.4, (0, boom(3.4, 55, 2.2)), (0.22, boom(2.6, 70, 4) * 0.6), (0.5, whoosh(2.8, 80, 900, 0.2, 1.8) * 0.5)), 256),
    "explosion_far": (boom(2.6, 45, 2.4), 256),
}
(OUT / "sounds").mkdir(parents=True, exist_ok=True)
index = {}
for name, (x, reach) in SOUNDS.items():
    x = (x / np.abs(x).max() * 0.89 * 32767).astype("<i2")
    subprocess.run(
        ["ffmpeg", "-loglevel", "error", "-y", "-f", "s16le", "-ar", str(R), "-ac", "1", "-i", "-", "-map_metadata", "-1"]
        + ["-fflags", "+bitexact", "-flags:a", "+bitexact", "-c:a", "libvorbis", "-q:a", "4", str(OUT / f"sounds/{name}.ogg")],
        input=x.tobytes(), check=True)
    index[name] = {"subtitle": f"subtitles.mobile_fighters.{name}",
                   "sounds": [{"name": f"mobile_fighters:{name}", "attenuation_distance": reach}]}
(OUT / "sounds.json").write_text(json.dumps(index, indent=2) + "\n")
print(len(index), "sounds")
