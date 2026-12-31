#!/usr/bin/env python3
"""Packs Starling Bench for a phone: python3 pack.py writes target/starling-bench.smod.

`cargo sunrise-mod build` packs it for a PC, and adds lines to the manifest that Starling 0.9 does not
know and refuses. This package has the source and the manifest as they are here. The same files always
make the same package."""
import pathlib
import zipfile

HERE = pathlib.Path(__file__).resolve().parent
FILES = ["Cargo.lock", "Cargo.toml", "icon.png", "sunrise-mod.toml"]


def main():
    to = HERE / "target/starling-bench.smod"
    to.parent.mkdir(exist_ok=True)
    names = FILES + sorted(p.relative_to(HERE).as_posix() for p in (HERE / "src").rglob("*.rs"))
    with zipfile.ZipFile(to, "w", zipfile.ZIP_DEFLATED, compresslevel=9) as z:
        for name in names:
            about = zipfile.ZipInfo(name, (1980, 1, 1, 0, 0, 0))
            about.compress_type, about.external_attr = zipfile.ZIP_DEFLATED, 0o644 << 16
            z.writestr(about, (HERE / name).read_bytes())
    print(f"{to} ({to.stat().st_size / 1024:.0f} KB)")


if __name__ == "__main__":
    main()
