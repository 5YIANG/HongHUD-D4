"""Audit the current export independently, without accessing an installation."""

import gzip
import json
from collections import Counter
from pathlib import Path

from PIL import Image

base = Path(__file__).resolve().parent
root = base / "library" / "74542_Win64Client_3_3_1" / "current"


def read(name):
    return json.loads((root / (name + ".json")).read_text(encoding="utf8"))


def check(value, context):
    if not value:
        raise ValueError(context)


report = read("report")
frames = read("frames")
tex = read("textures")
records = read("catalog")
seen = set()


def verify(file, expected):
    p = root / file
    check(p.resolve().is_relative_to(root), file)
    if file in seen:
        return
    with Image.open(p) as im:
        check(im.size == tuple(expected) and im.format == "WEBP", file)
        im.load()
    seen.add(file)


for v in tex.values():
    if v.get("file"):
        verify(v["file"], v["size"])
for u, (i, x, y, w, h, file) in frames.items():
    width, height = tex[str(i)]["size"]
    check(
        x >= 0 and y >= 0 and w > 0 and h > 0 and x + w <= width and y + h <= height, u
    )
    verify(file, (w, h))
for r in records:
    check(not r["key"].startswith(("S15_", "S14_", "S10_")), r["key"])
    check(r.get("reason") or r.get("file") or r["frames"], r["key"])
    check(all(str(u) in frames for u in r["frames"]), r["key"])
check(
    not report["imageErrors"] and not report["languageErrors"] and not report["errors"],
    report["build"],
)
check(len(read("boards")) == 80 and len(read("trees")) == 21, "unexpected tree count")
coverage = {}
for lang in report["languages"]:
    tables = json.loads(
        gzip.decompress((root / "locales" / (lang + ".json.gz")).read_bytes())
    )
    names = read("locales/" + lang + ".names")
    check(len(tables) == report["languages"][lang]["lists"], lang)
    coverage[lang] = dict(
        Counter(
            r["kind"]
            for r in records
            if r.get("locale") and not names.get(str(r["locale"]))
        )
    )
    check(all(names["classes"].get(c) for c in report["classes"].values()), lang)
for key, v in report["trees"].items():
    check(v["withIcon"] == v["powers"], key)
check(len(seen) > 0, "empty library")
print(len(seen), "decoded files", len(coverage), "verified locales", coverage["zhCN"])
