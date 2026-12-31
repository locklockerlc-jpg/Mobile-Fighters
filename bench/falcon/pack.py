#!/usr/bin/env python3
"""Builds the mod and writes target/falcon-bench.wasm, after a look at what Falcon would refuse."""
import json, pathlib, shutil, subprocess, sys

here = pathlib.Path(__file__).resolve().parent
target = "wasm32-unknown-unknown"
subprocess.run(["cargo", "build", "--release", "--locked", "--target", target], cwd=here, check=True)
built = here / "target" / target / "release" / "falcon_bench.wasm"
data = built.read_bytes()


def number(at):
    value = shift = 0
    while True:
        byte = data[at]
        at, value, shift = at + 1, value | (byte & 127) << shift, shift + 7
        if byte < 128:
            return value, at


def name(at):
    size, at = number(at)
    return data[at : at + size].decode(), at + size


assert data[:8] == b"\0asm\1\0\0\0", "it is not WebAssembly 1.0"
sections, at = {}, 8
while at < len(data):
    kind = data[at]
    size, start = number(at + 1)
    at = start + size
    if kind == 0:
        title, body = name(start)
        sections[title] = data[body:at]
    else:
        sections[kind] = start

manifest = json.loads(sections["falcon.mod"])
assert manifest["id"] and manifest["api_version"] == 2, "the manifest is not right"
assert 8 not in sections, "it has a start function"
count, at = number(sections[2])
for _ in range(count):
    module, at = name(at)
    what, at = name(at)
    assert module == "falcon" and data[at] == 0, f"it imports {module}.{what}"
    _, at = number(at + 1)
_, at = number(sections[5])
assert data[at] & 1, "its memory has no maximum"
low, at = number(at + 1)
assert low <= number(at)[0] <= 256, "it asks for too much memory"
assert len(data) <= 4 << 20, "it is too big"

to = here / "target" / "falcon-bench.wasm"
shutil.copyfile(built, to)
print(f"{to} ({len(data) // 1024} KB, {count} of Falcon's functions)")
