"""Read extra Power references for the current eight-class planner."""

import json
import struct
from pathlib import Path

from client_archive import cfg, loc, meta, t

build = cfg["build-name"]
if build != "74542_Win64Client_3_3_1":
    raise ValueError("Verify power layout before updating build")
root = Path(__file__).parent / "library" / build / "current"


def read(key):
    return json.loads((root / (key + ".json")).read_text(encoding="utf8"))


names = {i: n for g, i, n in t if g == 29}
rewards = read("rewards")
powers = {
    rewards[str(n["reward"])]["power"]
    for tree in read("trees").values()
    if not tree["key"].startswith(("Mercenary_", "Warplans_"))
    for n in tree["nodes"]
    if n["reward"]
}
mods = {}
for i in sorted(powers):
    buf = meta(i)
    off, size = struct.unpack_from("<II", buf, 3032)
    assert size % 96 == 0 and off + 16 + size <= len(buf)
    for j in range(off + 16, off + 16 + size, 96):
        key, _, num = struct.unpack_from("<III", buf, j)
        frame = struct.unpack_from("<I", buf, j + 76)[0]
        mods[f"{i}-{key}"] = [num, frame]
nodes = {}
for b in read("boards").values():
    if not b["key"].startswith("Paragon_"):
        continue
    for i in set(b["cells"]):
        if not i or i in nodes:
            continue
        buf = meta(i)
        power = struct.unpack_from("<I", buf, 40)[0]
        nodes[i] = (
            loc("Power_" + names[power]).get("desc", "") if power in names else ""
        )
print(len(mods), len(nodes), sum(bool(n) for n in nodes.values()))

# Retain attribute families for rare nodes. Scalar formulas are character-dependent.
rare = {}
for i in nodes:
    buf = meta(i)
    start, size = struct.unpack_from("<II", buf, 56)
    if size and size % 88 == 0:
        rare[i] = [
            struct.unpack_from("<I", buf, j)[0]
            for j in range(start + 16, start + 16 + size, 88)
        ]
glyphs = {}
affix_names = {i: n for g, i, n in t if g == 112}
for g, i, n in t:
    if g != 111 or not n.startswith("Rare_"):
        continue
    buf = meta(i)
    start, size = struct.unpack_from("<II", buf, 96)
    effects = []
    for j in range(start + 16, start + 16 + size, 4):
        a = struct.unpack_from("<I", buf, j)[0]
        if a not in affix_names:
            continue
        raw = meta(a)
        power = struct.unpack_from("<I", raw, 104)[0]
        text = loc("ParagonGlyphAffix_" + affix_names[a]).get("Desc")
        if not text and power in names:
            text = loc("Power_" + names[power]).get("desc")
        if text:
            effects.append(text)
    glyphs[i] = effects
(root / "planner.json").write_text(
    json.dumps(
        {"mods": mods, "nodes": nodes, "rare": rare, "glyphs": glyphs},
        ensure_ascii=False,
    ),
    encoding="utf8",
)
