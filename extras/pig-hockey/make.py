"""Makes pig-hockey.smod, touch controls for Starling, with their picture; and checks them.

    python3 extras/pig-hockey/make.py

Starling 0.9.3 imports touch layouts of Zalith Launcher 2, so layout.json is written as one. In the .smod
it does two jobs. Starling looks for a layout.json in any file it is handed before it looks for a mod, so
opening the .smod puts the controls on at once. Its Mods page wants a mod, and finds one: src/lib.rs, which
hands the same layout.json over after Compile.

The checks go by the rules of Starling's importer and touch controls (foreign.rs, custom.rs,
android_controls.rs and sprint.rs), written again here in short. They do not run Starling itself.
"""

import json
import uuid
import zipfile
from itertools import combinations
from pathlib import Path

HERE = Path(__file__).parent
WIDE, HIGH = 2400, 1080  # the phone Starling lays an imported layout out on

LMB = ("launcher_event", "GLFW_MOUSE_BUTTON_LEFT")
RMB = ("launcher_event", "GLFW_MOUSE_BUTTON_RIGHT")
key = lambda name: ("key", "GLFW_KEY_" + name)

# ARGB: fill, border, fill while pressed or switched on
RED = (0x99B3202A, 0xFFFF6B6B, 0xF2FF4D4D)
BLUE = (0x991C5FA8, 0xFF7CC4FF, 0xF23FA9FF)
GOLD = (0x99806012, 0xFFFFD257, 0xF2FFB800)
GREY = (0x8020242C, 0xFFB9C2CF, 0xE66C7787)

# label, key, centre x and y (of the screen), size and width (of the screen's height), colours,
# opacity, turns the view too, stays on until tapped again. Every button is one key and no more.
BUTTONS = [
    ("HIT", LMB, 0.835, 0.660, 0.250, 0.250, RED, 0.80, True, False),
    ("W-TAP", key("S"), 0.703, 0.730, 0.190, 0.190, BLUE, 0.80, True, False),
    ("JUMP", key("SPACE"), 0.935, 0.885, 0.180, 0.180, GREY, 0.75, True, False),
    ("SPRINT", key("LEFT_CONTROL"), 0.945, 0.600, 0.130, 0.130, GOLD, 0.80, False, True),
    # The same two again for index fingers, fainter. These don't turn the view: Starling gives a button
    # that does no dead zone, so every tap would push the aim off
    ("W-TAP", key("S"), 0.080, 0.230, 0.200, 0.200, BLUE, 0.55, False, False),
    ("HIT", LMB, 0.915, 0.230, 0.200, 0.200, RED, 0.55, False, False),
    # Small ones, out of the way. The top row stays in one half: a camera cutout moves the halves apart
    ("USE", RMB, 0.735, 0.920, 0.100, 0.100, GREY, 0.60, True, False),
    ("SNEAK", key("LEFT_SHIFT"), 0.812, 0.920, 0.100, 0.140, GREY, 0.60, False, False),
    ("MENU", key("ESCAPE"), 0.535, 0.055, 0.075, 0.1125, GREY, 0.60, False, False),
    ("CHAT", key("T"), 0.605, 0.055, 0.075, 0.1125, GREY, 0.60, False, False),
    ("INV", key("E"), 0.675, 0.055, 0.075, 0.1125, GREY, 0.60, False, False),
    ("TAB", key("TAB"), 0.745, 0.055, 0.075, 0.1125, GREY, 0.60, False, False),
]
# Small on purpose: the thumb has only a few millimetres to go to let go of forward and push again.
STICK = (0.140, 0.700, 0.260)
AIM = (0.48, 0.15, 0.64, 0.82)  # left free, for the thumb that aims


def ident(name):
    return str(uuid.uuid5(uuid.NAMESPACE_URL, "pig-hockey/" + name))


def place(x, y, w, h):
    """Zalith keeps a corner, out of 10000 of the room that the screen leaves the button."""
    w, h = w * HIGH, h * HIGH
    return {
        "x": round((x * WIDE - w / 2) / (WIDE - w) * 10000),
        "y": round((y * HIGH - h / 2) / (HIGH - h) * 10000),
    }


def layout(auto=False):
    """`auto`: each HIT taps S too, which is a macro. Only for a server whose owner allows it."""
    styles, buttons = {}, []
    for i, (label, (kind, code), x, y, h, w, colours, opacity, look, stays) in enumerate(BUTTONS):
        style = f"{colours[0]:08X}-{opacity}-{'round' if w == h else 'bar'}"
        fill, edge, on = colours
        look_of = {
            "alpha": opacity,
            "backgroundColor": fill,
            "contentColor": 0xFFFFFFFF,
            "borderWidth": 2,
            "borderColor": edge,
            "borderRadius": dict.fromkeys(
                ("topStart", "topEnd", "bottomEnd", "bottomStart"), 50.0 if w == h else 25.0
            ),
            "pressedAlpha": 1.0,
            "pressedBackgroundColor": on,
            "pressedContentColor": 0xFFFFFFFF,
            "pressedBorderWidth": 2,
            "pressedBorderColor": 0xFFFFFFFF,
            "pressedBorderRadius": dict.fromkeys(
                ("topStart", "topEnd", "bottomEnd", "bottomStart"), 50.0 if w == h else 25.0
            ),
        }
        styles[style] = {
            "name": style,
            "uuid": ident(style),
            "commonStyle": True,
            "lightStyle": look_of,
            "darkStyle": look_of,
        }
        buttons.append({
            "text": {"default": "AUTO" if auto and label == "HIT" else label, "matchQueue": []},
            "uuid": ident(f"button {i}"),
            "position": place(x, y, w, h),
            "buttonSize": {
                "type": "percentage",
                "widthDp": 50.0,
                "heightDp": 50.0,
                "widthPercentage": round(w * 10000),
                "heightPercentage": round(h * 10000),
                "widthReference": "screen_height",
                "heightReference": "screen_height",
            },
            "buttonStyle": ident(style),
            "textAlignment": "Center",
            "visibilityType": "in_game",
            "clickEvents": [{"type": kind, "key": code}]
            # After the hit: the hit still counts as a sprinting one
            + ([{"type": "key", "key": "GLFW_KEY_S"}] if auto and label == "HIT" else []),
            "isSwipple": False,
            "isPenetrable": look,
            "isToggleable": stays,
        })
    x, y, size = STICK
    return {
        "info": {
            "name": {"default": "Pig Hockey Auto" if auto else "Pig Hockey", "matchQueue": []},
            "author": {"default": "looblca", "matchQueue": []},
            "description": {"default": "HIT also W-taps. Only where the server owner allows it" if auto else "One key a button, no macros", "matchQueue": []},
            "versionCode": 3,
            "versionName": "1.2",
        },
        "layers": [{
            "name": "Rink",
            "uuid": ident("layer"),
            "hide": False,
            "visibilityType": "in_game",
            "normalButtons": buttons,
            "textBoxes": [],
            "joystickButtons": [{
                "uuid": ident("stick"),
                "position": place(x, y, size, size),
                "sizeType": "percentage",
                "sizePercentage": round(size * 10000),
                "visibilityType": "in_game",
            }],
        }],
        "styles": list(styles.values()),
        "editorVersion": 12,
    }


# --- What Starling makes of it ---

TOKENS = {
    "GLFW_MOUSE_BUTTON_LEFT": "key.mouse.left",
    "GLFW_MOUSE_BUTTON_RIGHT": "key.mouse.right",
    "GLFW_KEY_S": "key.keyboard.s",
    "GLFW_KEY_SPACE": "key.keyboard.space",
    "GLFW_KEY_LEFT_CONTROL": "key.keyboard.left.control",
    "GLFW_KEY_LEFT_SHIFT": "key.keyboard.left.shift",
    "GLFW_KEY_ESCAPE": "key.keyboard.escape",
    "GLFW_KEY_T": "key.keyboard.t",
    "GLFW_KEY_E": "key.keyboard.e",
    "GLFW_KEY_TAB": "key.keyboard.tab",
}


def imported(made, auto=False):
    """The buttons as Starling keeps them: a centre, a size and two ratios (`Widget::button`)."""
    out = []
    aspect = WIDE / HIGH
    for b in made["layers"][0]["normalButtons"]:
        w = b["buttonSize"]["widthPercentage"] / 10000 * HIGH
        h = b["buttonSize"]["heightPercentage"] / 10000 * HIGH
        x = (WIDE - w) * b["position"]["x"] / 10000
        y = (HIGH - h) * b["position"]["y"] / 10000
        fw, fh = w / WIDE, h / HIGH
        size = (fw * aspect * fh) ** 0.5
        ratios = fw * aspect / size, fh / size
        assert 0.045 <= size <= 0.45 and all(0.4 <= r <= 3.2 for r in ratios), "Starling would resize it"
        keys = [TOKENS[e["key"]] for e in b["clickEvents"]]
        hits = keys[0] == "key.mouse.left"
        assert keys[1:] == (["key.keyboard.s"] if auto and hits else []), "one key a button"
        out.append({
            "label": b["text"]["default"],
            "token": keys[0],
            "centre": (x / WIDE + fw / 2, y / HIGH + fh / 2),
            "size": (size * ratios[0], size * ratios[1]),
            "stays": b["isToggleable"],
            "turns": b["isPenetrable"],
        })
    return out


def rect(button, aspect):
    (x, y), (w, h) = button["centre"], button["size"]
    return x - w / aspect / 2, y - h / 2, x + w / aspect / 2, y + h / 2


def beside_cutout(button, aspect, left, right):
    """Starling moves what is in the left half off a left cutout, the rest off a right one (`safe_fit`)."""
    x0, y0, x1, y1 = rect(button, aspect)
    by = left if (x0 + x1) / 2 < 0.5 else -right
    return x0 + by, y0, x1 + by, y1


def apart(a, b):
    return a[2] <= b[0] or b[2] <= a[0] or a[3] <= b[1] or b[3] <= a[1]


def check_places(buttons):
    hub = (0.0, 0.0, 0.125, 0.09)  # Starling's own H and ... buttons
    hotbar = (0.31, 0.83, 0.69, 1.0)  # with the hearts and the food
    score = (0.87, 0.44, 1.0, 0.515)  # the scoreboard at the right edge
    for name, aspect in (("16:9", 16 / 9), ("19.5:9", 19.5 / 9), ("20:9", 20 / 9), ("21:9", 21 / 9)):
        rects = [(b["label"], rect(b, aspect)) for b in buttons]
        for label, r in rects:
            assert min(r) >= 0 and max(r) <= 1, f"{label} leaves the screen on {name}"
            for thing, taken in (("H menu", hub), ("hotbar", hotbar), ("scoreboard", score), ("room to aim", AIM)):
                assert apart(r, taken), f"{label} covers the {thing} on {name}"
        for left, right in ((0, 0), (0.05, 0), (0, 0.05), (0.05, 0.05)):
            rects = [(b["label"], beside_cutout(b, aspect, left, right)) for b in buttons]
            for label, r in rects:
                assert min(r) >= 0 and max(r) <= 1, f"{label} leaves the screen on {name}"
            for (one, a), (two, b) in combinations(rects, 2):
                assert apart(a, b), f"{one} and {two} overlap on {name}, cutout {left} {right}"


def turned(button, drift):
    """The view's turn, in degrees, when a finger slips by `drift` of the screen's width during a tap, with
    the sensitivities as they come (`camera_delta_with_mouse`; a button's finger has no dead zone)."""
    return drift * 180 * 1.75 if button["turns"] else 0.0


def check_aim(buttons):
    hit, _, _, _, left_wtap, right_hit = buttons[:6]
    for b in (left_wtap, right_hit):
        assert turned(b, 0.01) == 0, f"a tap on the index finger's {b['label']} moves the aim"
    assert turned(hit, 0.01) > 3, "the thumb aims on from HIT"


class Phone:
    """One tick is 50 ms. The stick and the buttons as `TouchControls::state` puts them together, the
    sprint as `SprintState::tick` does, and what the server hears."""

    def __init__(self, buttons):
        self.buttons = buttons
        self.fingers, self.latched = {}, set()
        self.stick = 0.0
        self.sprinting = self.told = self.server_sprints = False
        self.hits = []

    def down(self, finger, index):
        b = self.buttons[index]
        token = b["token"]
        if b["stays"]:
            self.latched ^= {token}
            if token not in self.latched:
                self.sprinting = False
            return
        fresh = token not in self.fingers.values() and token not in self.latched
        self.fingers[finger] = token
        if fresh and token == "key.mouse.left":
            self.hits.append("far" if self.server_sprints else "soft")
            self.server_sprints = False  # the server ends the sprint; the phone is not told

    def up(self, finger):
        self.fingers.pop(finger, None)

    def tick(self):
        held = set(self.fingers.values()) | self.latched
        forward = -1.0 if "key.keyboard.s" in held else self.stick
        ahead = forward > 0.15  # the stick's dead zone
        if not self.sprinting and ahead and "key.keyboard.left.control" in held:
            self.sprinting = True
        elif self.sprinting and not ahead:
            self.sprinting = False
        if self.sprinting != self.told:
            self.told = self.server_sprints = self.sprinting


def check_play(buttons):
    hit, wtap, _, sprint, left_wtap, right_hit = range(6)

    def running(sprints=True):
        phone = Phone(buttons)
        if sprints:
            phone.down(9, sprint)
        phone.stick = 1.0
        phone.tick()
        return phone

    def tap(phone, finger, index, ticks=2):
        phone.down(finger, index)
        for _ in range(ticks):
            phone.tick()
        phone.up(finger)
        phone.tick()

    phone = running()
    for _ in range(3):
        tap(phone, 1, hit)
    assert phone.hits == ["far", "soft", "soft"], "without a W-tap only the first goes far"

    for button in (wtap, left_wtap):
        phone = running()
        for _ in range(3):
            tap(phone, 1, hit)
            tap(phone, 2, button, ticks=1)
        assert phone.hits == ["far"] * 3, "a W-tap before each hit sends every one far"

    phone = running()
    tap(phone, 1, hit)
    phone.stick = 0.1
    phone.tick()
    phone.stick = 1.0
    phone.tick()
    tap(phone, 1, hit)
    assert phone.hits == ["far", "far"], "a flick of the stick is a W-tap too"

    phone = running(sprints=False)
    for _ in range(3):
        tap(phone, 1, hit)
    assert phone.hits == ["soft"] * 3, "with SPRINT off every touch is a dribble"

    phone = running()
    phone.down(1, hit)
    phone.down(2, right_hit)
    assert len(phone.hits) == 1, "both HIT buttons at once are one hit"

    for i, b in enumerate(buttons):  # one tap can never be more than one hit
        phone = running()
        tap(phone, 1, i, ticks=40)
        assert len(phone.hits) == (b["token"] == "key.mouse.left"), b["label"]


# --- The picture ---

def picture(buttons, to):
    from PIL import Image, ImageDraw, ImageFont

    w, h = WIDE, HIGH
    aspect = w / h
    bold = "/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf"
    font = lambda size: ImageFont.truetype(bold, size)
    image = Image.new("RGB", (w, h), (24, 22, 26))
    draw = ImageDraw.Draw(image, "RGBA")
    # A rink of our own
    rink = [(520, 215), (1880, 215), (2230, 830), (170, 830)]
    draw.polygon(rink, fill=(98, 116, 168), outline=(214, 190, 180), width=14)
    draw.line([(1200, 215), (1200, 830)], fill=(214, 190, 180), width=14)
    draw.ellipse((1080, 400, 1320, 570), fill=(150, 28, 32), outline=(214, 190, 180), width=14)
    draw.rounded_rectangle((830, 985, 1570, 1072), 8, fill=(40, 40, 44), outline=(140, 140, 146), width=4)

    def words(at, text, size, fill=(255, 255, 255, 255)):
        draw.text(at, text, font=font(size), fill=fill, anchor="mm", stroke_width=4,
                  stroke_fill=(0, 0, 0, 200), align="center")

    x, y, size = STICK
    r = size * h / 2
    x, y = x * w, y * h
    draw.ellipse((x - r, y - r, x + r, y + r), fill=(26, 23, 38, 190), outline=(107, 91, 149), width=6)
    draw.ellipse((x - r * .42, y - r * .42, x + r * .42, y + r * .42), fill=(216, 206, 255, 230))
    words((x, y + r + 34), "MOVE", 34)
    for b, made in zip(buttons, BUTTONS):
        x0, y0, x1, y1 = rect(b, aspect)
        box = (x0 * w, y0 * h, x1 * w, y1 * h)
        fill, edge, _ = made[6]
        rgba = lambda c: ((c >> 16) & 255, (c >> 8) & 255, c & 255, round((c >> 24) * made[7]))
        corner = min(box[2] - box[0], box[3] - box[1]) * (0.5 if made[4] == made[5] else 0.25)
        draw.rounded_rectangle(box, corner, fill=rgba(fill), outline=rgba(edge), width=6)
        words(((box[0] + box[2]) / 2, (box[1] + box[3]) / 2), b["label"],
              min(58, round((box[2] - box[0]) / max(len(b["label"]), 3) * 1.05)))
    words(((AIM[0] + AIM[2]) / 2 * w + 30, 0.64 * h), "aim here", 34, (255, 255, 255, 190))
    words((0.08 * w, 0.365 * h), "left index", 30, (190, 220, 255, 255))
    words((0.915 * w, 0.365 * h), "right index", 30, (255, 200, 200, 255))
    image.resize((1200, 540), Image.LANCZOS).quantize(96).save(to, optimize=True)


def icon(to):
    from PIL import Image, ImageDraw

    n = 512
    image = Image.new("RGBA", (n, n))
    draw = ImageDraw.Draw(image)
    draw.rounded_rectangle((0, 0, n - 1, n - 1), 96, fill=(98, 128, 190))
    draw.rectangle((0, 244, n, 268), fill=(196, 48, 52))
    draw.rounded_rectangle((96, 84, 416, 404), 36, fill=(240, 160, 160))
    for x in (96, 336):
        draw.rectangle((x, 184, x + 80, 224), fill=(255, 255, 255))
        draw.rectangle((x + (0 if x == 96 else 40), 184, x + (40 if x == 96 else 80), 224), fill=(24, 22, 26))
    draw.rounded_rectangle((176, 244, 336, 340), 16, fill=(214, 112, 116))
    for x in (200, 280):
        draw.rectangle((x, 276, x + 32, 308), fill=(122, 48, 56))
    draw.ellipse((146, 416, 366, 484), fill=(24, 22, 26))
    image.resize((128, 128), Image.LANCZOS).save(to, optimize=True)


# --- The .smod ---

INSIDE = ["sunrise-mod.toml", "Cargo.toml", "Cargo.lock", "src/lib.rs", "layout.json", "icon.png"]


def pack(to):
    """The same files always make the same .smod."""
    with zipfile.ZipFile(to, "w", zipfile.ZIP_DEFLATED) as smod:
        for name in INSIDE:
            entry = zipfile.ZipInfo(name, (2026, 1, 1, 0, 0, 0))
            entry.compress_type = zipfile.ZIP_DEFLATED
            entry.external_attr = 0o100644 << 16
            smod.writestr(entry, (HERE / name).read_bytes())
    # As Starling opens it: the first bytes, then layout.json at the top
    assert to.read_bytes()[:4] == b"PK\x03\x04"
    with zipfile.ZipFile(to) as smod:
        assert imported(json.loads(smod.read("layout.json"))) == imported(layout())


def pack_auto(to):
    """Only the layout, no mod: it is opened, not compiled."""
    made = layout(auto=True)
    check_places(imported(made, auto=True))
    entry = zipfile.ZipInfo("layout.json", (2026, 1, 1, 0, 0, 0))
    entry.compress_type = zipfile.ZIP_DEFLATED
    entry.external_attr = 0o100644 << 16
    with zipfile.ZipFile(to, "w") as smod:
        smod.writestr(entry, json.dumps(made, indent=1) + "\n")


if __name__ == "__main__":
    made = layout()
    buttons = imported(made)
    check_places(buttons)
    check_play(buttons)
    check_aim(buttons)
    (HERE / "layout.json").write_text(json.dumps(made, indent=1) + "\n")
    picture(buttons, HERE / "layout.png")
    icon(HERE / "icon.png")
    pack(HERE / "pig-hockey.smod")
    pack_auto(HERE / "pig-hockey-auto.smod")
    print(f"{len(buttons)} buttons, all checks passed")
