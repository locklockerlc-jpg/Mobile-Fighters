#!/usr/bin/env python3
"""Plays Mobile Fighters by remote control, in the real game: builds the mod, starts Sunrise with it,
flies the jet, takes pictures and hunts for bugs. It adds nothing to the mod. All of it goes through
Sunrise's own `sunrise-ctl`, whose socket only this computer can reach.

Run it from the mod's folder: python3 .claude/skills/remote-control/jet.py help
Needs nothing but Python 3.9. SKILL.md, next to it, says how to use it."""
import base64
import concurrent.futures
import hashlib
import json
import math
import os
import pathlib
import re
import shutil
import signal
import subprocess
import sys
import tarfile
import tempfile
import time
import urllib.request

KIT = pathlib.Path(os.environ.get("MF_KIT") or pathlib.Path.home() / ".cache/mobile-fighters")
SOCKET, PIDS = KIT / "game.sock", KIT / "pids.json"
RESOURCES, MINECRAFT = KIT / "resources", KIT / "minecraft"
SHOTS = pathlib.Path(os.environ.get("MF_SHOTS") or KIT / "shots")
MOD = next((p for p in [pathlib.Path.cwd(), *pathlib.Path(__file__).resolve().parents] if (p / "sunrise-mod.toml").is_file()), None)
# Only worlds that are named so are built in, blown up and crashed into.
WORLD = "jettest"
# The jets, the blocks a second the README gives each in the speed modes.
JETS = {
    "f22": ("mobile_fighters:fighter", {"slow": 26, "fast": 72, "realistic": 670, "radar": 670}),
    "su57": ("mobile_fighters:su57", {"slow": 25, "fast": 68, "realistic": 593, "radar": 593}),
    "f16": ("mobile_fighters:f16", {"slow": 26, "fast": 70, "realistic": 589, "radar": 589}),
    "sr71": ("mobile_fighters:sr71", {"slow": 28, "fast": 88, "realistic": 980, "radar": 980}),
}
JET, SPEEDS = JETS[os.environ.get("MF_JET", "f22")]
# For pictures: how much further off a longer jet is seen from, how far ahead its middle is, and its cockpit.
SIZES = {"mobile_fighters:sr71": (1.6, 2.8, 12.7)}
# These have no weapon, and the tests that need one leave them out.
UNARMED = {"mobile_fighters:sr71"}
RELEASES = "https://github.com/sunrise-org/sunrise/releases/download"
LINUX = "x86_64-unknown-linux-gnu"
# Sunrise's own key, as in .github/workflows/check.yml.
KEY = bytes.fromhex("302a300506032b6570032100") + base64.b64decode("r53xb3cuafGxZSicLz06KC+xXp9NJdPH8snNmXo5pAc=")
SYSTEM = {
    "Xvfb": "xvfb", "java": "openjdk-25-jdk-headless", "openssl": "openssl",
    "libvulkan.so.1": "libvulkan1", "libvulkan_lvp.so": "mesa-vulkan-drivers", "libasound.so.2": "libasound2t64",
    "libudev.so.1": "libudev1", "libxkbcommon-x11.so.0": "libxkbcommon-x11-0", "libX11-xcb.so.1": "libx11-xcb1",
    "libXcursor.so.1": "libxcursor1", "libXi.so.6": "libxi6", "libXrandr.so.2": "libxrandr2",
}


# What the pilot can choose, the key that goes on to the next, and where the mod keeps it (Kept in src/lib.rs).
CHOICES = {
    "speed": ("ctrl", ["slow", "fast", "realistic", "radar"], "realistic"),
    "controls": ("b", ["easy", "stunt"], "easy"),
    "camera": ("f5", ["chase", "far", "steady", "wing", "front", "fly_by"], "chase"),
    "smoke": ("r", ["off", "white", "red", "blue", "yellow"], "off"),
}


class Trouble(Exception):
    """Something the one who runs this can do something about."""


def say(*words):
    print(*words, flush=True)


# ------------------------------------------------------------------------------ getting it all ready

def pin():
    if not MOD:
        raise Trouble("run this from the mod's folder: there is no sunrise-mod.toml here")
    return re.search(r'^sunrise = "([0-9a-f]{40})"', (MOD / "sunrise-mod.toml").read_text(), re.M)[1]


def fetch(url, to, sha1=None):
    """Into the file `to`, once, and only whole."""
    if to.is_file() and (sha1 is None or hashlib.sha1(to.read_bytes()).hexdigest() == sha1):
        return 0
    to.parent.mkdir(parents=True, exist_ok=True)
    for again in range(4):
        try:
            with urllib.request.urlopen(url, timeout=60) as r:
                data = r.read()
            if sha1 and hashlib.sha1(data).hexdigest() != sha1:
                raise OSError("it is not the file it should be")
            part = to.with_name(to.name + ".part")
            part.write_bytes(data)
            part.replace(to)
            return len(data)
        except OSError as e:
            if again == 3:
                raise Trouble(f"{url}: {e}") from e
            time.sleep(1 + again)


def all_at_once(jobs, many=16):
    with concurrent.futures.ThreadPoolExecutor(many) as pool:
        return sum(pool.map(lambda job: fetch(*job), jobs))


def signed(folder, release, signature):
    """Goes on only if Sunrise signed the list of checksums for this release, and every file is on it."""
    message = f"horizon release {release}\n".encode() + (folder / "SHA256SUMS").read_bytes()
    with tempfile.TemporaryDirectory() as t:
        t = pathlib.Path(t)
        (t / "key").write_bytes(KEY)
        (t / "message").write_bytes(message)
        for line in (folder / signature).read_text().split():
            (t / "sig").write_bytes(base64.b64decode(line))
            ask = ["openssl", "pkeyutl", "-verify", "-rawin", "-pubin", "-keyform", "DER", "-inkey", t / "key", "-in", t / "message", "-sigfile", t / "sig"]
            if subprocess.run(ask, capture_output=True).returncode == 0:
                break
        else:
            raise Trouble(f"{release} is not signed by Sunrise: nothing of it is used")
    sums = dict(reversed(line.split(maxsplit=1)) for line in (folder / "SHA256SUMS").read_text().splitlines())
    for file in folder.iterdir():
        if file.is_file() and not file.name.startswith("SHA256SUMS"):
            if hashlib.sha256(file.read_bytes()).hexdigest() != sums.get(file.name):
                file.unlink()
                raise Trouble(f"{file.name} did not arrive whole: run setup again")


def unpack(archive, to):
    to.mkdir(parents=True, exist_ok=True)
    with tarfile.open(archive) as tar:
        tar.extractall(to, filter="data") if hasattr(tarfile, "data_filter") else tar.extractall(to)


def missing():
    known = subprocess.run(["ldconfig", "-p"], capture_output=True, text=True).stdout
    lost = []
    for thing, package in SYSTEM.items():
        there = shutil.which(thing) or thing in known or any(pathlib.Path("/usr/lib").glob(f"*/{thing}"))
        if not there:
            lost.append(package)
    return lost


def setup(args):
    """setup [--minecraft DIR | --download-minecraft]: gets the game this mod is made for (Linux)"""
    if not sys.platform.startswith("linux"):
        raise Trouble("setup and start are for Linux. On this computer start the game yourself: SKILL.md, 'On your own PC'")
    if lost := missing():
        raise Trouble("first install: sudo apt-get install -y --no-install-recommends " + " ".join(lost))
    began, commit = time.time(), pin()
    tags = subprocess.run(["git", "ls-remote", "--tags", "https://github.com/sunrise-org/sunrise", f"dev-*-{commit[:7]}"], capture_output=True, text=True).stdout
    found = re.search(r"refs/tags/(dev-\S+?)(\^\{\})?$", tags, re.M)
    if not found:
        raise Trouble(f"Sunrise has no packaged game for {commit[:7]}")
    game, sdk = found[1], f"sdk-{commit}"
    files = ["sdk.json", "surface.json", "api-source.tar.xz", "build-data.tar.xz"] + [f"{n}-{LINUX}.tar.xz" for n in ("api", "runtime", "engine", "tool")]
    # A packaged game's first signature is for its channel; the second is for this very build.
    for release, signature, wanted in ((game, "SHA256SUMS.v2.sig", ["sunrise-linux-x86_64.tar.gz"]), (sdk, "SHA256SUMS.sig", files)):
        all_at_once([(f"{RELEASES}/{release}/{f}", KIT / release / f) for f in ["SHA256SUMS", signature, *wanted]])
        signed(KIT / release, release, signature)
    unpack(KIT / game / "sunrise-linux-x86_64.tar.gz", KIT / "game")
    unpack(KIT / sdk / f"tool-{LINUX}.tar.xz", KIT / "bin")
    say(f"the game and the kit are here ({time.time() - began:.0f} s)")

    prepare = KIT / "game/sunrise-linux-x86_64/sunrise-prepare"
    if subprocess.run([prepare, "--check", "--output", RESOURCES], capture_output=True).returncode == 0:
        say("Minecraft's files were prepared before")
    else:
        extra = []
        if "--minecraft" in args:
            extra = ["--minecraft-dir", args[args.index("--minecraft") + 1]]
        elif "--download-minecraft" in args:
            download_minecraft(json.loads((prepare.parent / "research-lock.json").read_text())["minecraft"])
            extra = ["--minecraft-dir", MINECRAFT, "--server-jar", MINECRAFT / "server.jar"]
        with open(KIT / "prepare.log", "w") as log:
            if subprocess.run([prepare, "--prepare", "--complete", *extra, "--output", RESOURCES], stdout=log, stderr=log).returncode:
                raise Trouble(f"Minecraft's files could not be prepared: see {KIT / 'prepare.log'}\n"
                              "They come from your own Minecraft: play Java Edition once, or give --minecraft DIR,\n"
                              "or, if you own the game, --download-minecraft gets them from Mojang")
    say(f"ready after {time.time() - began:.0f} s. Next: jet.py start")


def download_minecraft(lock):
    """From Mojang's own servers, each file checked. For those who own the game."""
    version = lock["version"]
    about = MINECRAFT / f"versions/{version}/{version}.json"
    fetch(f"https://piston-meta.mojang.com/v1/packages/{lock['manifest_sha1']}/{version}.json", about, lock["manifest_sha1"])
    d = json.loads(about.read_text())
    index = MINECRAFT / f"assets/indexes/{d['assetIndex']['id']}.json"
    fetch(d["assetIndex"]["url"], index, d["assetIndex"]["sha1"])
    down = d["downloads"]
    jobs = [(down["client"]["url"], about.with_suffix(".jar"), down["client"]["sha1"]), (down["server"]["url"], MINECRAFT / "server.jar", down["server"]["sha1"])]
    for lib in d["libraries"]:
        rules, file = lib.get("rules"), lib.get("downloads", {}).get("artifact")
        if file and (not rules or any(r["action"] == "allow" and r.get("os", {}).get("name") in (None, "linux") for r in rules)):
            jobs.append((file["url"], MINECRAFT / "libraries" / file["path"], file["sha1"]))
    for h in {o["hash"] for o in json.loads(index.read_text())["objects"].values()}:
        jobs.append((f"https://resources.download.minecraft.net/{h[:2]}/{h}", MINECRAFT / "assets/objects" / h[:2] / h, h))
    say(f"got {all_at_once(jobs, 24) / 1e6:.0f} MB from Mojang")


# ----------------------------------------------------------------------------- talking with the game

def controller():
    """Sunrise's own remote control: the kit's, or that of the newest game its launcher has."""
    exe = "sunrise-ctl.exe" if os.name == "nt" else "sunrise-ctl"
    home = pathlib.Path.home()
    data = {"win32": pathlib.Path(os.environ.get("APPDATA", home)), "darwin": home / "Library/Application Support"}.get(sys.platform, home / ".local/share")
    launcher = pathlib.Path(os.environ.get("SUNRISE_LAUNCHER_HOME") or data / "sunrise-launcher")
    newest = sorted(launcher.glob(f"versions/*/{exe}"), key=lambda p: p.stat().st_mtime, reverse=True)
    for there in [os.environ.get("SUNRISE_CTL"), KIT / "game/sunrise-linux-x86_64" / exe, *newest, shutil.which(exe)]:
        if there and pathlib.Path(there).is_file():
            return str(there)
    raise Trouble("sunrise-ctl is not here: run setup, or set SUNRISE_CTL to where it is")


class Game:
    """One open line to the game. Commands: docs/sunrise-ctl-commands.md in Sunrise's repository."""

    def __init__(self):
        # Without a game of our own: the one the player started, with Agent Control on.
        own = ["--socket", str(SOCKET)] if SOCKET.exists() else []
        self.line = subprocess.Popen([controller(), *own, "script", "--keep-going"], stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True, bufsize=1)
        self.do("hello")

    def ask(self, command):
        try:
            self.line.stdin.write(command + "\n")
            self.line.stdin.flush()
            answer = self.line.stdout.readline()
        except OSError:
            answer = ""
        if not answer:
            raise Trouble("the game is gone. Its last words: jet.py log")
        return json.loads(answer)

    def do(self, command):
        answer = self.ask(command)
        if "error" in answer:
            raise Trouble(f"{command}: {answer['error']}")
        return answer

    def cheat(self, command):
        """A slash command, once the land it is for has loaded: how many things it did, by its own account."""
        for _ in range(60):
            answer = self.ask("command " + command)
            if "not loaded" not in " ".join(answer.get("chat", [])):
                return answer.get("result") or 0
            self.wait(4)
        raise Trouble(f"the land did not load for: {command}")

    def now(self):
        s = self.do("state")
        if not s["player"]:
            raise Trouble("no world is open")
        return s

    def at(self):
        s = self.now()
        return s["ticks"], s["player"]["position"]

    def heard(self, sound):
        """How often a sound of the mod's has been played so far: what cannot be seen in numbers can be heard."""
        return self.do("status")["heard"].get("mobile_fighters:" + sound, 0)

    def falls_softly(self):
        """The ticks left of a slow fall: a parachute has 6000 at most."""
        return next((e["duration_ticks"] for e in self.now()["player"]["effects"] if e["id"].endswith("slow_falling")), 0)

    def wait(self, ticks):
        self.do(f"wait {max(1, round(ticks))}")

    def go(self, x, y, z):
        """Puts the player there, by the server's hand: it takes back a long way done by sunrise-ctl's own tp."""
        self.cheat(f"tp @s {float(x)} {float(y)} {float(z)}")
        for _ in range(100):
            self.wait(2)
            now = self.at()[1]
            # Not how high: there may be nothing there yet to stand on.
            if math.hypot(now[0] - x, now[2] - z) < 8:
                self.do("wait-ready 60")
                return
        raise Trouble(f"the player does not get to {x} {y} {z}: they are at {now}")

    def get_out(self):
        """Out of whatever the player sits in. On foot this does nothing."""
        self.do("key shift down")
        self.wait(12)
        self.do("key shift up")

    def revive(self):
        """Brings a dead player back. True if they were dead."""
        if self.do("status")["screen"] != "dead":
            return False
        # The button takes a second to wake up.
        for _ in range(20):
            self.wait(10)
            if "error" not in self.ask("respawn"):
                self.wait(20)
                self.do("wait-ready 60")
                return True
        raise Trouble("the dead player does not come back")

    def mine(self):
        """That this is a world to be wrecked, and not one somebody lives in."""
        name = self.now()["world"] or ""
        if not name.startswith(WORLD):
            raise Trouble(f"'{name}' is not a test world: this builds and blows things up only in worlds whose names begin with '{WORLD}'")

    def shot(self, name):
        path = pathlib.Path(name)
        path = path if path.is_absolute() else SHOTS / path
        path = path.with_suffix(".png")
        path.parent.mkdir(parents=True, exist_ok=True)
        self.do(f'screenshot "{path}"')
        return path


def alive(pid):
    try:
        os.kill(pid, 0)
        return True
    except OSError:
        return False


def start(args):
    """start [WORLD] [--window]: builds the mod as it is now, starts the game with it, opens a world"""
    world = next((a for a in args if not a.startswith("-")), WORLD)
    window = "--window" in args
    if not RESOURCES.is_dir():
        raise Trouble("run setup first")
    if SOCKET.exists():
        try:
            Game()
        except Trouble:
            SOCKET.unlink()
        else:
            raise Trouble("a game runs already: jet.py stop")
    env = {**os.environ, "SUNRISE_SDK_BASE": str(KIT), "PATH": f"{KIT / 'bin'}{os.pathsep}{os.environ['PATH']}"}
    pids, began = {}, time.time()
    if not window:
        # Drawn into memory. Its window system still wants a display to talk to.
        number = next(n for n in range(77, 99) if not pathlib.Path(f"/tmp/.X11-unix/X{n}").exists())
        env["DISPLAY"] = f":{number}"
        pids["display"] = subprocess.Popen(["Xvfb", f":{number}", "-screen", "0", "1280x720x24", "-nolisten", "tcp"], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, start_new_session=True).pid
    size = os.environ.get("MF_SIZE", "960x540").split("x")
    run = ["cargo", "sunrise-mod", "run", "--resources", str(RESOURCES), "--", "--control-socket", str(SOCKET), "--width", size[0], "--height", size[1]]
    with open(KIT / "game.log", "w") as log:
        child = subprocess.Popen(run + ([] if window else ["--offscreen"]), cwd=MOD, env=env, stdout=log, stderr=log, stdin=subprocess.DEVNULL, start_new_session=True)
    pids["game"] = child.pid
    PIDS.write_text(json.dumps(pids))
    game = None
    while not game:
        if child.poll() is not None or time.time() - began > 900:
            stop([])
            raise Trouble("the game did not start:\n" + tail(12))
        time.sleep(1)
        if SOCKET.exists():
            try:
                game = Game()
            except Trouble:
                pass
    say(f"the game is up after {time.time() - began:.0f} s")
    if any(w["id"] == "continue" for w in game.do("ui")["widgets"]):
        game.ask("click continue")
    for option in ("pauseOnLostFocus false", "tutorialStep none"):
        game.ask("options-set " + option)
    game.do(f"render-distance {os.environ.get('MF_CHUNKS', '6')}")
    game.do(f"open {world} 22 creative")
    game.do("wait-ready 90")
    if world.startswith(WORLD):
        for rule in ("spawn_mobs false", "advance_time false", "advance_weather false"):
            game.cheat("gamerule " + rule)
        game.cheat("time set noon")
    say(f"in the world '{world}' after {time.time() - began:.0f} s. Next: jet.py board, or jet.py test")


def stop(_):
    """stop: saves and ends the game that start began"""
    pids = json.loads(PIDS.read_text()) if PIDS.is_file() else {}
    if SOCKET.exists():
        subprocess.run([controller(), "--socket", str(SOCKET), "--timeout", "20", "quit"], capture_output=True)
    for _ in range(40):
        if "game" not in pids or not alive(pids["game"]):
            break
        time.sleep(0.5)
        try:
            os.waitpid(pids["game"], os.WNOHANG)
        except OSError:
            pass
    for pid in pids.values():
        # Each leads a group of its own, begun by start.
        if alive(pid):
            os.killpg(pid, signal.SIGTERM)
    PIDS.unlink(missing_ok=True)
    SOCKET.unlink(missing_ok=True)
    say("stopped")


def tail(lines):
    log = KIT / "game.log"
    text = log.read_text(errors="replace").splitlines() if log.is_file() else []
    return "\n".join([line[:300] for line in text if not line.startswith("ALSA")][-lines:])


# ------------------------------------------------------------------------------------------- flying

class Field:
    """A runway high over the land, and a new one each time: old jets and craters are not in the way."""
    HIGH, LONG = 200, 170

    def __init__(self, game):
        game.mine()
        self.g = game
        game.ask("release")
        game.revive()
        game.cheat("gamemode creative")
        game.get_out()
        count = KIT / "runways"
        lane = int(count.read_text()) + 1 if count.is_file() else 0
        KIT.mkdir(parents=True, exist_ok=True)
        count.write_text(str(lane))
        self.x = lane * 48
        game.go(self.x + 0.5, self.HIGH + 20, self.LONG // 2)
        for low, high in ((0, 7), (8, 15), (16, 23)):
            game.cheat(f"fill {self.box(low, high)} minecraft:air")
        if game.cheat(f"fill {self.box(-1, -1)} minecraft:light_gray_concrete") == 0:
            raise Trouble("the runway could not be built here")
        game.cheat(f"fill {self.x} {self.HIGH - 1} 0 {self.x} {self.HIGH - 1} {self.LONG} minecraft:white_concrete")
        for tidy in ("clear @s", "effect clear @s", "kill @e[type=item]"):
            game.cheat(tidy)

    def box(self, low, high, near=0, far=LONG):
        return f"{self.x - 8} {self.HIGH + low} {near} {self.x + 8} {self.HIGH + high} {far}"

    def wall(self, z, block="minecraft:oak_planks", high=15):
        """Across the runway: how many blocks it has."""
        return self.g.cheat(f"fill {self.box(0, high, z, z + 2)} {block}")

    def left(self, z, block="minecraft:oak_planks", high=15):
        """How many of them still stand. They become birch, so ask once."""
        return self.g.cheat(f"fill {self.box(0, high, z, z + 2)} minecraft:birch_planks replace {block}")

    def house(self, z, wide=5, high=6, block="minecraft:stone_bricks"):
        """A hollow one with a floor every six blocks: how many blocks it has."""
        a, b, up = self.x - wide, self.x + wide, self.HIGH
        whole = self.g.cheat(f"fill {a} {up} {z} {b} {up + high} {z + 2 * wide} {block} hollow")
        for y in range(up + 6, up + high, 6):
            whole += self.g.cheat(f"fill {a + 1} {y} {z + 1} {b - 1} {y} {z + 2 * wide - 1} {block}")
        return whole

    def rubble(self, z, wide=5, high=6, low=0, block="minecraft:stone_bricks"):
        """How many of its blocks still stand, `low` blocks up and more. Ask once."""
        a, b, up = self.x - wide, self.x + wide, self.HIGH
        return self.g.cheat(f"fill {a} {up + low} {z} {b} {up + high} {z + 2 * wide} minecraft:birch_planks replace {block}")

    def holes(self):
        """How many blocks the runway has lost."""
        return self.g.cheat(f"fill {self.box(-1, -1)} minecraft:glass replace minecraft:air")

    def jet(self, z=8, sit=True):
        g = self.g
        g.go(self.x + 0.5, self.HIGH, z)
        g.cheat(f"give @s {JET}")
        g.wait(3)
        g.do("select 1")
        self.put_down()
        if sit:
            self.climb_in()

    def put_down(self):
        g = self.g
        jets = lambda: g.do("status")["server"]["entities"].get(JET, 0)
        before = jets()
        for _ in range(8):
            # Each time: word of the way here may come late, and turns the view back.
            g.do("look 0 40")
            g.wait(2)
            g.do("use-item")
            for _ in range(8):
                g.wait(3)
                if jets() > before:
                    return
        raise Trouble(f"the jet could not be set out: {g.shot('trouble')}")

    def climb_in(self):
        g = self.g
        for _ in range(4):
            g.do("look 0 15")
            g.wait(2)
            g.do("mouse right click")
            for _ in range(8):
                g.wait(3)
                if g.do("status")["riding"] is not None:
                    break
            else:
                continue
            break
        else:
            raise Trouble(f"could not get into the jet: {g.shot('trouble')}")
        g.do("look 0 0")
        for what, (_, _, usual) in CHOICES.items():
            Pilot(g).choose(what, usual)


class Pilot:
    """Flies the jet the player sits in, with the keys and the mouse, as a player does."""
    # Mouse for a degree, as measured in the game at its usual sensitivity.
    MOUSE = 100 / 15

    def __init__(self, game):
        self.g = game

    def going(self, ticks=8):
        """Blocks a second, how steeply up and which way it goes, from where it is and where it is then."""
        (t0, a), _, (t1, b) = self.g.at(), self.g.wait(ticks), self.g.at()
        go = [(q - p) / max(t1 - t0, 1) * 20 for p, q in zip(a, b)]
        flat = math.hypot(go[0], go[2])
        return {"at": b, "tick": t1, "speed": math.hypot(flat, go[1]), "climb": math.degrees(math.atan2(go[1], flat)), "heading": math.degrees(math.atan2(-go[0], go[2]))}

    def chosen(self, what):
        """What the mod has kept. None for a game that start did not begin: its files are elsewhere."""
        kept = MOD / "target/sunrise-mod/run/game/sunrise-mods/.sunrise-mod-data/mobile_fighters" if MOD else None
        if not kept or not SOCKET.exists():
            return None
        file, (_, options, usual) = kept / what, CHOICES[what]
        return options[int(file.read_text())] if file.is_file() else usual

    def choose(self, what, wanted):
        key, options, _ = CHOICES[what]
        if wanted not in options:
            raise Trouble(f"{what} is one of: {' '.join(options)}")
        for _ in range(3 * len(options)):
            if self.chosen(what) in (wanted, None):
                return
            self.g.do(f"key {key} tap")
            self.g.wait(6)
        raise Trouble(f"{what} does not change to {wanted}")

    def key(self, key, ticks):
        self.g.do(f"key {key} down")
        self.g.wait(ticks)
        self.g.do(f"key {key} up")

    def steer(self, right, up):
        self.g.do(f"mouse-move {right * self.MOUSE:.1f} {-up * self.MOUSE:.1f}")

    def level(self, climb=0.0):
        """Until it goes so steeply."""
        for _ in range(12):
            off = climb - self.going(6)["climb"]
            if abs(off) < 1.5:
                return
            self.steer(0, max(-20, min(20, off * 0.8)))
            self.g.wait(6)

    def until(self, done, seconds, ticks=4):
        """Goes on until `done` is content with how it goes, or None."""
        end = self.g.at()[0] + seconds * 20
        while True:
            now = self.going(ticks)
            if done(now):
                return now
            if now["tick"] > end:
                return None

    def take_off(self, height=30):
        # Whatever the last flight left it in: slower ones level off by themselves lower than this.
        self.choose("speed", "realistic")
        self.g.do("key w down")
        up = self.until(lambda n: n["at"][1] > Field.HIGH + height, 25)
        if not up:
            raise Trouble("it did not take off")
        return up


def board(args):
    """board: builds a runway in the test world, with a jet on it, and climbs in"""
    game = Game()
    Field(game).jet()
    say("in the jet:", game.shot("board"))


def info(args):
    """info: where the jet is, and how it goes"""
    game = Game()
    n, s = Pilot(game).going(), game.do("status")
    say(f"at {' '.join(f'{v:.1f}' for v in n['at'])}  {n['speed']:.1f} blocks/s  climbs {n['climb']:.0f}  heads {n['heading']:.0f}  "
        f"health {s['player']['health']}  {s['fps']:.0f} fps  chunks {s['chunks']}  entity ridden {s['riding']}")


HELP = """fly "STEPS": flies by steps, with ; between them:
    hold KEY[+KEY] SECONDS   w s a d space shift v ...      tap KEY         ctrl f5 r b e ...
    down KEY / up KEY        for keys held on through others  click left|right / press left|right SECONDS
    steer RIGHT UP           degrees, by the mouse          level [CLIMB]   until it climbs so steeply
    choose WHAT WHICH        speed slow|fast|realistic|radar, controls easy|stunt, camera ..., smoke ...
    wait SECONDS             shot NAME                      info
  as in: fly "down w; wait 8; level; steer 45 0; wait 3; shot turn; click right; up w\""""


def fly(args):
    game = Game()
    pilot = Pilot(game)
    try:
        for step in filter(None, (s.strip() for s in " ".join(args).split(";"))):
            word, *rest = step.split()
            if word in ("hold", "press"):
                things = rest[0].split("+")
                kind = "key" if word == "hold" else "mouse"
                for thing in things:
                    game.do(f"{kind} {thing} down")
                game.wait(float(rest[1]) * 20)
                for thing in things:
                    game.do(f"{kind} {thing} up")
            elif word == "tap":
                game.do(f"key {rest[0]} tap")
            elif word in ("down", "up"):
                game.do(f"key {rest[0]} {word}")
            elif word == "click":
                game.do(f"mouse {rest[0]} click")
            elif word == "steer":
                pilot.steer(float(rest[0]), float(rest[1]))
            elif word == "level":
                pilot.level(float(rest[0]) if rest else 0.0)
            elif word == "choose":
                pilot.choose(rest[0], rest[1])
            elif word == "wait":
                game.wait(float(rest[0]) * 20)
            elif word == "shot":
                say(game.shot(rest[0]))
            elif word == "info":
                n = pilot.going()
                say(f"at {' '.join(f'{v:.0f}' for v in n['at'])}  {n['speed']:.0f} blocks/s  climbs {n['climb']:.0f}  heads {n['heading']:.0f}")
            else:
                raise Trouble(f"no step is called '{word}'")
    except (IndexError, KeyError, ValueError) as e:
        raise Trouble(f"'{step}' is not a whole step: {e}") from e


def shot(args):
    """shot [NAME]: a picture of what the player sees"""
    say(Game().shot(args[0] if args else time.strftime("shot-%H%M%S")))


def model(args):
    """model [NAME]: pictures of the parked jet from all round, to judge its shape and its paint"""
    game, name = Game(), args[0] if args else "model"
    field = Field(game)
    field.jet(z=60, sit=False)
    more, middle, cockpit = SIZES.get(JET, (1, 0, 4))
    x, z = field.x + 0.5, 61.8
    game.cheat("gamemode spectator")
    game.do("select 9")
    game.do("key f1 tap")
    # The runway lies just above them.
    game.ask("options-set renderClouds false")
    try:
        for view, (dx, dy, dz) in {
            "front": (0, 1.5, 14), "front-left": (8, 3, 11), "left": (12, 1.5, 0), "back-left": (9, 4, -11),
            "back": (0, 3, -14), "above": (0.1, 14, 0), "below": (4, -7, 5), "nose": (3, 1.5, 11), "cockpit": (2.5, 3, 7),
        }.items():
            near = view in ("nose", "cockpit")
            by, at = (1, z + cockpit - 4) if near else (more, z + middle)
            eye = (x + dx * by, Field.HIGH + 1.7 + dy * by, at + dz * by)
            if dy < 0:
                game.cheat(f"fill {field.box(-1, -1, 40, 84)} minecraft:barrier")
            game.go(eye[0], eye[1] - 1.62, eye[2])
            game.do(f"look-at {x} {Field.HIGH + 1.7} {at + (4 if near else 0)}")
            game.wait(4)
            say(game.shot(f"{name}-{view}"))
    finally:
        game.ask("options-set renderClouds true")
        game.do("key f1 tap")
        game.cheat("gamemode creative")


# --------------------------------------------------------------------------------- hunting for bugs

def test_takeoff(game, field):
    "it leaves the runway by itself, in time, and climbs"
    field.jet()
    pilot = Pilot(game)
    z = game.at()[1][2]
    game.do("key w down")
    up = pilot.until(lambda n: n["at"][1] > Field.HIGH + 2, 15, 2)
    yield up is not None, "takes off"
    if up:
        yield up["at"][2] - z < Field.LONG - 20, f"needs {up['at'][2] - z:.0f} blocks of runway"
        yield pilot.until(lambda n: n["at"][1] > Field.HIGH + 30, 10) is not None, "climbs 30 blocks"


def test_speeds(game, field):
    "each of the four speed modes reaches the speed the README gives"
    field.jet()
    pilot = Pilot(game)
    pilot.take_off(40)
    pilot.level()
    for mode, right in SPEEDS.items():
        pilot.choose("speed", mode)
        last, steady = 0.0, 0
        for _ in range(60):
            speed = pilot.going(20)["speed"]
            steady = steady + 1 if abs(speed - last) < max(0.6, speed * 0.004) else 0
            last = speed
            if steady == 2:
                break
        yield abs(last - right) <= right * 0.03, f"{mode}: {last:.0f} blocks a second, where the README says {right}"


def test_far(game, field):
    "at top speed the jet outruns the world, and flies on"
    field.jet()
    pilot = Pilot(game)
    pilot.take_off(40)
    pilot.level(1)
    most = SPEEDS["realistic"] * 0.9
    fast = pilot.until(lambda n: n["speed"] > most, 40)
    yield fast is not None, f"goes past {most:.0f} blocks a second"
    before = pilot.going()
    game.wait(100)
    after, s = pilot.going(), game.do("status")
    gone = math.dist(before["at"], after["at"]) / (after["tick"] - before["tick"]) * 20
    yield gone > most, f"keeps {gone:.0f} blocks a second with {s['chunks']} chunks loaded"
    yield abs(after["heading"] - before["heading"]) < 2, "keeps its heading"
    say("   ", game.shot("test-far"))


def test_brakes(game, field):
    "the brakes stop it on the runway"
    field.jet()
    pilot = Pilot(game)
    pilot.key("w", 25)
    rolls = pilot.going(4)["speed"]
    game.do("key s down")
    stops = pilot.until(lambda n: n["speed"] < 0.5, 12)
    yield stops is not None, f"stops from {rolls:.0f} blocks a second"
    yield field.holes() == 0, "leaves the runway whole"


def test_parachutes(game, field):
    "the Su-57 and the SR-71 brake with parachutes, and get rid of them; the others have none"
    field.jet()
    pilot = Pilot(game)
    pilot.choose("speed", "fast")
    before = game.heard("parachute_open")
    pilot.key("w", 26)
    a = game.at()[1]
    game.do("key s down")
    game.wait(6)
    say("   ", game.shot("test-parachutes"))
    stops = pilot.until(lambda n: n["speed"] < 0.5, 12)
    opened = game.heard("parachute_open") - before
    yield stops is not None, f"stands after {math.dist(a, game.at()[1]):.1f} blocks"
    yield (opened > 0) == (JET in (JETS["su57"][0], JETS["sr71"][0])), f"parachutes were heard {opened} times"


def test_cobra(game, field):
    "with S held and the mouse pulled up the Su-57 rears up, loses its speed and flies on; the others just climb"
    field.jet()
    pilot = Pilot(game)
    pilot.take_off(40)
    pilot.choose("speed", "fast")
    pilot.level()
    # It is still slowing down from the faster mode it took off in.
    # A fast one comes out of land that is not loaded yet: until it is, the game knows of no jet, and
    # where the pilot is comes in jumps.
    steady = lambda n: 0.9 < n["speed"] / SPEEDS["fast"] < 1.05 and game.do("status")["riding"] is not None
    pilot.until(lambda n: steady(n) and steady(pilot.going(12)), 40, 12)
    before = pilot.going(12)
    game.do("key w up")
    game.do("key s down")
    game.wait(3)
    # A flick of the wrist, not a jump.
    for _ in range(6):
        pilot.steer(0, 18)
        game.wait(1)
    game.wait(8)
    say("   ", game.shot("test-cobra"))
    during = pilot.going(6)
    game.do("key s up")
    game.do("key w down")
    # As before: over land that is not loaded yet the game knows of no jet for a moment.
    after = pilot.until(lambda n: n["speed"] > 25 and game.do("status")["riding"] is not None, 20)
    lost = during["speed"] / before["speed"]
    if JET == JETS["su57"][0]:
        yield lost < 0.65, f"from {before['speed']:.0f} down to {during['speed']:.0f} blocks a second"
    else:
        yield lost > 0.65, f"from {before['speed']:.0f} to {during['speed']:.0f} blocks a second"
    yield after is not None, "flies on"


def test_eject(game, field):
    "a tap of Shift does nothing in the air, holding it ejects, and the parachute stays open to the ground"
    game.cheat("gamemode survival")
    field.jet()
    pilot = Pilot(game)
    pilot.take_off(12)
    game.do("key shift tap")
    game.wait(12)
    yield game.now()["player"]["position"][1] > Field.HIGH + 12 and pilot.going()["speed"] > 25, "a tap does not eject"
    game.do("key shift down")
    out = pilot.until(lambda n: n["speed"] * math.cos(math.radians(n["climb"])) < 25, 8)
    game.do("key shift up")
    game.do("key w up")
    yield out is not None, "holding it gets the pilot out"
    # Longer than the slowest answer to anything: whoever still hangs on it then does so to the ground.
    game.wait(60)
    yield game.falls_softly() > 0, "3 seconds later the parachute is still open"
    # Home, still in the air: the land out there may be a sea.
    game.cheat("effect give @s minecraft:instant_health 1 5")
    game.go(field.x + 0.5, Field.HIGH + 12, 40)
    down = pilot.until(lambda n: game.now()["player"]["on_ground"] or game.do("status")["screen"] == "dead", 30)
    game.wait(30)
    s = game.do("status")
    yield down is not None and s["screen"] != "dead" and s["player"]["health"] >= 20, f"lands with {s['player']['health']:.0f} of 20 health"
    yield not game.falls_softly(), "and is packed then"


def test_potion(game, field):
    "a parachute leaves the pilot's own slow falling potion alone"
    field.jet()
    pilot = Pilot(game)
    pilot.take_off(12)
    game.cheat("effect give @s minecraft:slow_falling 900 0")
    game.do("key shift down")
    # A slow computer shows its pilot in the jet for seconds after they are out.
    out = pilot.until(lambda n: game.do("status")["riding"] is None, 10)
    game.do("key shift up")
    game.do("key w up")
    yield out is not None, "holding Shift gets the pilot out, in Creative too"
    game.wait(60)
    left = game.falls_softly()
    yield left and left <= 6000, "3 seconds later they hang from the parachute, and the potion waits"
    game.go(field.x + 0.5, Field.HIGH + 4, 40)
    pilot.until(lambda n: game.now()["player"]["on_ground"], 20)
    game.wait(60)
    yield game.falls_softly() > 15000, "a potion of 15 minutes is still there after landing"


def test_missile(game, field):
    "a missile flies out ahead, and hits what is there"
    field.jet()
    pilot = Pilot(game)
    whole = field.wall(165, high=31)
    before = game.heard("missile_launch")
    game.do("key w down")
    pilot.until(lambda n: n["at"][1] > Field.HIGH + 4, 15, 1)
    game.do("mouse right click")
    game.do("key w up")
    # Over the wall, once the missile is on its way: it goes where the nose points as it leaves.
    game.wait(5)
    pilot.steer(0, 45)
    game.wait(40)
    yield game.heard("missile_launch") > before, "leaves the jet"
    # The jet has gone so far by now that the wall may not be loaded any more.
    game.get_out()
    game.go(field.x + 0.5, Field.HIGH + 10, 120)
    left = field.left(165, high=31)
    yield left < whole, f"breaks {whole - left} of the wall's {whole} blocks"


def test_unarmed(game, field):
    "the SR-71 has no weapons: both mouse buttons held down do nothing; the others fire"
    field.jet()
    pilot = Pilot(game)
    whole = field.wall(165, high=31)
    before = [game.heard(s) for s in ("missile_launch", "cannon_empty", "weapon_bay_open")]
    game.do("key w down")
    pilot.until(lambda n: n["at"][1] > Field.HIGH + 4, 15, 1)
    game.do("mouse right click")
    game.do("mouse left down")
    game.wait(6)
    say("   ", game.shot("test-unarmed"))
    pilot.steer(0, 45)
    game.wait(30)
    game.do("mouse left up")
    after = [game.heard(s) for s in ("missile_launch", "cannon_empty", "weapon_bay_open")]
    yield (after == before) == (JET in UNARMED), f"launches, clicks and bays heard: {[b - a for a, b in zip(before, after)]}"
    game.do("key w up")
    game.get_out()
    game.go(field.x + 0.5, Field.HIGH + 10, 120)
    yield (field.left(165, high=31) == whole) == (JET in UNARMED), "leaves the wall ahead whole, if it has no weapons, and not if it has"


def test_missile_on_ground(game, field):
    "a missile let go while rolling does not go off under its own jet"
    field.jet()
    pilot = Pilot(game)
    pilot.key("w", 22)
    game.do("mouse right click")
    game.do("key s down")
    game.wait(30)
    yield (holes := field.holes()) == 0, f"the runway under the jet loses {holes} blocks"


def shot_from_the_roll(game):
    """One missile at what stands on the runway, and time for it to come down."""
    pilot = Pilot(game)
    hits = game.heard("missile_hit")
    pilot.key("w", 14)
    game.do("mouse right click")
    game.do("key s down")
    game.wait(100)
    game.do("key s up")
    return game.heard("missile_hit") - hits


def test_house(game, field):
    "one missile brings down a house of stone"
    field.jet()
    whole = field.house(90)
    hits = shot_from_the_roll(game)
    say("   ", game.shot("test-house"))
    yield hits == 1, f"goes off {hits} times"
    left = field.rubble(90)
    yield left < whole * 0.3, f"{left} of the house's {whole} blocks still stand"
    yield (holes := field.holes()) < 90, f"the crater is {holes} blocks of the runway"


def test_tower(game, field):
    "a tower that is hit at its foot comes down, all of it"
    field.jet()
    whole = field.house(90, 3, 30)
    shot_from_the_roll(game)
    say("   ", game.shot("test-tower"))
    left = field.rubble(90, 3, 30, 4)
    yield left < whole * 0.05, f"{left} of the tower's {whole} blocks still hang in the air"


def test_ground_attack(game, field):
    "off a high platform, down at a house: one missile wrecks it"
    up, z = Field.HIGH + 40, 135
    whole = field.house(z, 5, 8)
    game.go(field.x + 0.5, up + 10, -60)
    game.cheat(f"fill {field.x - 8} {up - 1} -110 {field.x + 8} {up - 1} -40 minecraft:light_gray_concrete")
    field.HIGH = up
    field.jet(-106)
    field.HIGH = Field.HIGH
    pilot = Pilot(game)
    pilot.choose("speed", "slow")
    game.do("key w down")
    pilot.until(lambda n: n["at"][2] > -45, 20, 2)

    def goal():
        at = game.at()[1]
        return math.degrees(math.atan2(Field.HIGH + 4 - at[1], z - at[2]))

    pilot.level(goal())
    pilot.level(goal())
    hits, far = game.heard("missile_hit"), z - game.at()[1][2]
    game.do("mouse right click")
    game.wait(3)
    say("   ", game.shot("test-ground-attack"))
    pilot.steer(0, 12)
    game.wait(60)
    yield game.heard("missile_hit") == hits + 1, f"goes off, let go {far:.0f} blocks before the house"
    left = field.rubble(z, 5, 8)
    yield left < whole * 0.75, f"{left} of the house's {whole} blocks still stand"


def test_griefing(game, field):
    "missiles leave blocks alone where the game's rule mob_griefing says so"
    game.cheat("gamerule mob_griefing false")
    try:
        launched, broke = test_missile(game, field)
        yield launched
        yield not broke[0], "with mob_griefing off, a missile " + broke[1]
    finally:
        game.cheat("gamerule mob_griefing true")


def test_crash(game, field):
    "flying into a wall ends the jet, and its pilot"
    game.cheat("gamemode survival")
    field.jet()
    whole = field.wall(110, "minecraft:stone", 23)
    game.do("key w down")
    # On a slow computer the game hears of its own death seconds late. The fireball is there at once.
    for _ in range(75):
        game.wait(4)
        if game.do("status")["screen"] == "dead":
            break
    yield game.revive(), "the pilot does not survive it"
    game.do("key w up")
    # Back from where the dead wake up.
    game.go(field.x + 0.5, Field.HIGH, 40)
    left = field.left(110, "minecraft:stone", 23)
    yield left < whole, f"tears {whole - left} blocks out of the wall"
    yield game.do("status")["riding"] is None, "nobody sits in a jet that is gone"


def test_pickup(game, field):
    "an empty jet can be hit to pack it, and set out again"
    game.cheat("gamemode survival")
    field.jet(sit=False)
    count = lambda: game.cheat(f"clear @s {JET} 0")
    yield count() == 0, "setting it out uses it up"
    game.do("look 0 15")
    game.do("mouse left click")
    game.wait(12)
    yield count() == 1, "a hit gives it back"
    game.do("select 1")
    field.put_down()
    field.climb_in()
    yield True, "it can be set out and boarded again"


def test_views(game, field):
    "all six cameras work, and no key leaves the jet broken"
    field.jet()
    pilot = Pilot(game)
    pilot.take_off(40)
    pilot.level()
    for n in range(6):
        game.do("key f5 tap")
        game.wait(24)
        say("   ", game.shot(f"test-view-{n + 1}"))
    for key in ("r", "b", "v", "space", "b", "r"):
        game.do(f"key {key} tap")
        game.wait(4)
    game.do("key e tap")
    game.wait(6)
    say("   ", game.shot("test-menu"))
    game.do("key e tap")
    yield pilot.going()["speed"] > 25, "flies on through all of it"


def test_reload(game, field):
    "a parked jet is still there when the world is opened again"
    field.jet(sit=False)
    world = game.now()["world"]
    at = game.at()[1]
    game.do("pause")
    # The menu takes a moment to be drawn, and no ticks go by in it.
    for _ in range(40):
        leave = [w["id"] for w in game.do("ui")["widgets"] if "title" in w["label"].lower() or "quit" in w["label"].lower()]
        if leave:
            break
        time.sleep(0.25)
    else:
        game.do("key escape tap")
        raise Trouble("the pause menu has no way out of the world")
    leave = leave[0]
    game.do(f"click {leave}")
    game.do("wait-for screen title --timeout 30")
    game.do(f"open {world}")
    game.do("wait-ready 60")
    yield math.dist(at, game.at()[1]) < 2, "the player is where they were"
    field.climb_in()
    yield True, "the jet is there, and can be boarded"


TESTS = {name[5:]: f for name, f in list(globals().items()) if name.startswith("test_")}
# Those that fire something.
ARMED = {"missile", "missile_on_ground", "house", "tower", "ground_attack", "griefing"}


def test(args):
    """test [NAME...]: flies the bug hunt, or some of it (test list names them all)"""
    if args == ["list"]:
        return [say(f"{name:18} {f.__doc__}") for name, f in TESTS.items()]
    if wrong := [a for a in args if a not in TESTS]:
        raise Trouble(f"no test is called {' or '.join(wrong)}: jet.py test list")
    game, bad = Game(), []
    for name in args or TESTS:
        if JET in UNARMED and name in ARMED:
            say(f"{name}: left out, this jet has no weapons")
            continue
        began = time.time()
        say(f"{name}: {TESTS[name].__doc__}")
        since = game.do("events --limit 1")["last"]
        try:
            for ok, what in TESTS[name](game, Field(game)):
                say("   ok  " if ok else "   BUG ", what)
                if not ok:
                    bad.append(f"{name}: {what}")
        except Trouble as e:
            say("   ??   could not be finished:", e)
            bad.append(f"{name}: could not be finished: {e}")
            told = [e.get("text") or e["event"] for e in game.do(f"events --since {since}")["events"]][-4:]
            say("       the game's last events:", "; ".join(told) or "none")
        finally:
            game.ask("release")
        say(f"   {time.time() - began:.0f} s")
    # No jet is left to fly round the world by itself.
    game.revive()
    game.cheat("gamemode creative")
    game.get_out()
    faults = [line for line in tail(4000).splitlines() if "panicked" in line or ("ERROR" in line and "mobile" in line.lower())]
    bad += faults
    say(f"\n{len(bad)} found" + "".join(f"\n  {b}" for b in bad))
    return len(bad)


def ctl(args):
    """ctl COMMAND...: any command of sunrise-ctl's, as in: ctl looking-at (ctl help lists them)"""
    own = ["--socket", str(SOCKET)] if SOCKET.exists() else []
    return subprocess.run([controller(), *own, *args]).returncode


def log(args):
    """log [LINES]: the end of what the game wrote"""
    say(tail(int(args[0]) if args else 40))


def helps(_):
    say(__doc__ + "\n")
    for f in (setup, start, board, info, fly, shot, model, test, ctl, log, stop):
        say(f"  {f.__doc__ or HELP}")
    say("  With --jet su57, --jet f16 or --jet sr71, board, model and test take that one instead of the F-22.")


COMMANDS = {"setup": setup, "start": start, "stop": stop, "board": board, "info": info, "fly": fly, "shot": shot, "model": model, "test": test, "ctl": ctl, "log": log, "help": helps}

if __name__ == "__main__":
    words = sys.argv[1:]
    if "--jet" in words:
        n = words.index("--jet")
        which = words[n + 1] if n + 1 < len(words) else ""
        if which not in JETS:
            sys.exit(f"--jet is one of: {' '.join(JETS)}")
        JET, SPEEDS = JETS[which]
        del words[n : n + 2]
    word, *rest = words or ["help"]
    if word not in COMMANDS:
        sys.exit(f"no command is called '{word}': jet.py help")
    try:
        result = COMMANDS[word](rest)
        sys.exit(1 if isinstance(result, int) and result else 0)
    except Trouble as e:
        sys.exit(f"jet.py: {e}")
