"""Rebuild the six shaping prism pools from the local 74542 archive."""
import argparse
import gzip
import io
import json
import re
import struct
import sys
from pathlib import Path

from PIL import Image

ROOT = Path(__file__).resolve().parents[2]
DATA = ROOT / "data"
BUILD = "3.3.1.74542"
KINDS = ("Offensive", "Defensive", "Resource", "Utility", "Resistance", "Skill")


def check(ok, context):
    if not ok:
        raise ValueError(context)


def uint(data, offset):
    return struct.unpack_from("<I", data, offset)[0]


def array(data, offset, stride):
    start, size = struct.unpack_from("<II", data, offset + 8)
    check(size % stride == 0 and start + size <= len(data), (offset, start, size))
    return range(start, start + size, stride)


def label(text):
    return "".join(re.findall("[一-鿿]", text))


def generate(client, catalog_path):
    sys.path.insert(0, str(ROOT / "experiments/build-planner"))
    sys.argv = [sys.argv[0], str(client)]
    import client_archive as archive

    def record(group, name):
        sno = archive.byname[group, name]
        data = archive.meta(sno)[16:]
        check(uint(data, 0) == sno, name)
        return sno, data

    items = []
    images = {}
    for kind in KINDS:
        recipe = "X2_Recipe_HoradricCube_AddAffix_" + kind
        sno, data = record(49, recipe)
        ingredients = [uint(data, j + 4) for j in array(data, 136, 112)]
        stones = [name for g, i, name in archive.t if g == 73 and i in ingredients
                  and name.startswith("X2_HoradricCube_TuningStone_")]
        check(len(stones) == 1, recipe)
        key = stones[0]
        item, definition = record(73, key)
        frame = uint(definition, 424)
        texture = archive.icons[frame][0]
        check(texture == archive.byname[44, "2DInventory_Tuning_Stone"], key)
        image = archive.crop(frame)
        check(image.size == (120, 180), key)
        images[DATA / "prism_icons" / f"{item}.webp"] = image
        name = re.sub(r"\{[^}]+\}", "", archive.loc("Item_" + key)["Name"])
        _, change = record(49, f"X2_HoradricCube_ChangeAffix_{kind}_To_{kind}")
        # Recipe.tItemModificationDescription.tTargetItemAffixSelector
        check(data[560:588] == change[560:588], recipe)
        mask, mode, category, _, _, skill, tag = struct.unpack_from("<7I", data, 560)
        check(mask == 245 and mode in (1, 4, 5), recipe)
        field, value = {1: ("eAffixCategory", category), 4: ("gbidAffixSkillTag", skill),
                        5: ("gbidAffixTag", tag)}[mode]
        items.append(dict(snoItem=item, key=key, name=name, frame=frame, snoTexture=texture,
                          snoRecipe=sno, eAffixSelectorType=mode, dwExcludedAffixTypes=mask,
                          **{field: value}))

    with gzip.open(catalog_path) as src:
        catalog = json.load(src)["affix"]
    rows = {}
    for entry in catalog:
        if not entry.get("new") or entry.get("tempered"):
            continue
        sno, data = record(104, entry["key"])
        check(sno == entry["id"], entry["key"])
        # 74542 ordinary equipment variants in this catalog; exclude charms and seals.
        if uint(data, 8) not in (1027, 1035, 1091):
            continue
        category = uint(data, 16)
        check(category == entry["category"] and uint(data, 64) > 0 and not uint(data, 344)
              and array(data, 112, 4), sno)
        # Match the template to the client attribute and its parameter (e.g. Power SNO).
        [offset] = array(data, 176, 104)
        [attribute] = entry["attributes"]
        check(uint(data, offset + 16) == (attribute["id"] & 0xffffffff)
              and uint(data, offset + 28) == (attribute.get("param", -1) & 0xffffffff), sno)
        skills = {uint(data, j) for j in array(data, 216, 4)}
        tags = {uint(data, j) for j in array(data, 328, 4)}
        pool = [p["snoItem"] for p in items if p.get("eAffixCategory") == category
                or p.get("gbidAffixSkillTag") in skills or p.get("gbidAffixTag") in tags]
        text = label(entry["descTpl"])
        check(text and pool, sno)
        percent = "%" in entry["descTpl"]
        row = rows.setdefault(text, dict(label=text, snoItem=pool, snoAffix=[]))
        if not row["snoAffix"] and percent:
            row["percent"] = True
        check(row.get("percent", False) == percent, (text, sno, "unit"))
        check(row["snoItem"] == pool and sno not in row["snoAffix"], (text, sno))
        row["snoAffix"].append(sno)
    return dict(build=BUILD, items=items, entries=list(rows.values())), images


def audit(table):
    source = ROOT / "test/fixtures/prisms-pr30.json"
    original = json.loads(source.read_text(encoding="utf8"))["entries"]
    names = {x["snoItem"]: x["name"].removesuffix("调谐棱柱") for x in table["items"]}
    rows = {x["label"]: x for x in table["entries"]}
    check(len(original) == len(rows) == len({label(x) for x, _ in original}) == 287, "coverage")
    errors = []
    for text, expected in original:
        row = rows.get(label(text))
        actual = [names[i] for i in row["snoItem"]] if row else None
        if expected != actual:
            errors.append((text, expected, actual))
    check(not errors, errors)
    print(len(rows), "labels matched,", sum(len(r["snoAffix"]) for r in rows.values()),
          "affix SNOs,", sum(len(r["snoItem"]) > 1 for r in rows.values()), "multi-pool")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--client", required=True, type=Path)
    parser.add_argument("--catalog", type=Path, default=DATA / "import-catalog.json.gz")
    parser.add_argument("--write", action="store_true")
    args = parser.parse_args()
    info = (args.client / ".build.info").read_text().splitlines()
    active = next(line.split("|") for line in info if line.split("|")[1] == "1")
    check(BUILD in active, "Recheck the record layout for this build")
    table, images = generate(args.client, args.catalog)
    audit(table)
    path = DATA / "prisms.json"
    content = (json.dumps(table, ensure_ascii=False, indent=2) + "\n").encode()
    outputs = {path: content}
    for target, image in images.items():
        buf = io.BytesIO()
        image.save(buf, "WEBP", lossless=True, exact=True)
        outputs[target] = buf.getvalue()
        check(Image.open(io.BytesIO(outputs[target])).convert("RGBA").tobytes()
              == image.convert("RGBA").tobytes(), target)
    if args.write:
        for target, data in outputs.items():
            target.parent.mkdir(exist_ok=True)
            target.write_bytes(data)
    else:
        check(path.read_bytes().replace(b"\r\n", b"\n") == content, path)
        for target, image in images.items():
            with Image.open(target) as saved:
                check(saved.size == image.size and saved.convert("RGBA").tobytes()
                      == image.convert("RGBA").tobytes(), target)
    print("Verified", len(images), "client frames")


if __name__ == "__main__":
    main()
