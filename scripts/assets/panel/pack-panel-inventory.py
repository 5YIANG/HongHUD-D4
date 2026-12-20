"""Refresh the desktop panel artwork from the read-only client and local exports."""
import argparse
import re
import struct
import io
import json
import subprocess
import sys
import tempfile
from pathlib import Path

parser = argparse.ArgumentParser()
parser.add_argument("--client", required=True)
parser.add_argument("--preview", type=Path, required=True)
parser.add_argument("--write", action="store_true")
args = parser.parse_args()
root = Path(__file__).resolve().parents[3]
preview = args.preview.resolve()
sys.path.insert(0, str(root / "experiments/build-planner"))
sys.argv = [sys.argv[0], args.client]
from client_archive import cfg, crop, icons, d, atlas, loc, meta, t, f
from PIL import Image

data = root / "data"
build = cfg["build-name"]
if build != "74542_Win64Client_3_3_1" or data.resolve().is_relative_to(d):
    raise ValueError("Review UI atlas bindings before changing builds")
current = preview / "library" / build / "current"
if json.loads((current / "report.json").read_bytes())["build"] != build:
    raise ValueError("Export does not match the client build")
index = json.loads((data / "panel-index.json").read_bytes())
pack = (data / "panel.pack").read_bytes()
assets = {k: (pack[p:p+n], origin) for k, (p,n,origin) in index.items()}


def put(key, frame):
    dest = io.BytesIO()
    art = crop(frame)
    if key == "card-base":
        art = art.convert("RGB").point([min(255, c + d) for d in (13, 11, 10) for c in range(256)])
    elif key in ("card-tl", "card-tr", "card-bl", "card-br", "card-left", "card-right",
                 "card-top", "card-bottom", "tooltip-titlebar"):
        gain = 1.07 if key == "tooltip-titlebar" else 1.29
        art = art.convert("RGBA").point([min(255, round(c * gain)) for c in range(256)] * 3
                                         + list(range(256)))
    art.save(dest, "WEBP", lossless=True)
    assets[key] = (dest.getvalue(), f"client/{build}/{icons[frame][0]}/{frame}")


# Bake the tooltip's linear-light blend for both sRGB source-over renderers.
# Preserve base texture detail through the transparent parts of each tile.
# The neutral level and midtone gain are measured on 1440p client captures.
def tooltip_layer(tiles):
    from math import sqrt
    from functools import lru_cache

    @lru_cache(None)
    def channel(c, a, base):
        alpha = a / 255
        opacity = sqrt(alpha)
        gain = 1 + 0.14 * (1 - (c / 255) ** 2)
        value = ((gain * c) ** 2.2 * alpha + base ** 2.2 * (1 - alpha)) ** (1 / 2.2)
        return min(255, max(0, round(base + (value - base) / opacity)))

    def convert(pixel):
        r, g, b, a = pixel
        if not a:
            return pixel
        return channel(r, a, 33), channel(g, a, 31), channel(b, a, 28), round(sqrt(a * 255))

    pixels = tiles.get_flattened_data() if hasattr(tiles, "get_flattened_data") else tiles.getdata()
    tiles.putdata([convert(p) for p in pixels])


# Compact inventory frames. The padded variants in the same atlas have different UVs.
for name, frame in dict(common=3351808818, magic=1362789514, rare=2981962611,
                        legendary=144632516, unique=3483999424, mythic=3713760855,
                        set=34636341).items():
    assert icons[frame][0] == 48489 and crop(frame).size == (138, 216)
    put("inventory-" + name, frame)
put("inventory-socket", 376327111)
put("inventory-stone", 2378938754)
assert icons[199549110][0] == 456381
put("tooltip-titlebar", 199549110)
# Repack the nine UVs into CSS border-image order without resampling.
for grade, texture in dict(common=602969, magic=602965, rare=602273, legendary=602944,
                           unique=602967, mythic=2004595, set=602968).items():
    sheet = atlas(texture)
    assert sheet.size == (392,392)
    tiles = Image.new("RGBA",(384,384))
    for row, y in enumerate((261,131,1)):
        for col, x in enumerate((1,131,261) if row == 1 else (131,1,261)):
            tiles.paste(sheet.crop((x,y,x+128,y+128)), (128*col,128*row))
    dest = io.BytesIO()
    tooltip_layer(tiles)
    tiles.save(dest,"WEBP",lossless=True)
    assets["tooltip-"+grade] = (dest.getvalue(), f"client/{build}/{texture}")
for part, frame in dict(tl=4146987251,tr=3713853190,bl=1477700437,br=1526734248,
                        top=3758777576,bottom=1764126282,left=3780277120,right=202353459,
                        divider=4137763948, base=1927892788).items():
    put("card-"+part,frame)


def name_hash(name):
    value = 0
    for byte in name.encode("ascii"):
        value = (value * 33 + byte) & 0xffffffff
    return value


# Resolve the exact icon token (case-sensitive) from the 74542 tooltip table.
ui_icons = loc("UIFontIcons")
for key, suffix in {
    "bullet": "AttributeBullet", "greater": "AttributeBullet_GreaterAffix",
    "masterwork": "AttributeBullet_Masterworked", "enhanced": "AttributeBullet_MasterworkedGreater",
    "temper-greater": "AttributeBullet_TemperedGreaterAffix", "reroll": "AffixReroll",
    "transfiguration": "AttributeBullet_Transfigured",
    "legendary": "AttributeLegendary", "unique": "AttributeUnique", "mythic": "AttributeMythic",
    "temper": "AttributeTempering",
    **{"temper-" + group.lower().removesuffix("s"): "AttributeTemper_" + group
       for group in ("Weapons", "Offensive", "Defensive", "Utility", "Mobility", "Resource")},
}.items():
    token = ui_icons["ItemTooltip" + suffix].split(",")[0].removeprefix("{icon:")
    frame = name_hash(token)
    assert icons[frame][0] == {"reroll": 3088, "temper": 2429126}.get(key, 48990)
    put("card-" + key, frame)
assets.pop("card-aspect", None)

# TemperedItemLabelGroups names use lowercase hashes in Recipe. Its affix
# array is relative to the 16-byte SNO header. Ignore ambiguous memberships.
labels = re.findall(rb"[A-Za-z_]{5,}", meta(1841463))
groups = {name_hash(v.decode().lower()): v.decode().lower().removesuffix("s") for v in labels}
assert set(groups.values()) == {"weapon", "offensive", "defensive", "utility", "mobility", "resource"}
affixes = {i: name for g, i, name in t if g == 104}
memberships = {}
for g, i, name in t:
    if g != 49 or "Tempering_" not in name or "meta/" + str(i) not in f:
        continue
    recipe = meta(i)
    group = groups.get(struct.unpack_from("<I", recipe, 236)[0])
    offset, size = struct.unpack_from("<II", recipe, 248)
    if not group or not size:
        continue
    assert offset + size + 16 <= len(recipe) and size % 4 == 0
    for (affix,) in struct.iter_unpack("<I", recipe[16+offset:16+offset+size]):
        if affix in affixes:
            memberships.setdefault(affixes[affix], set()).add(group)
temper_groups = {k: next(iter(v)) for k, v in sorted(memberships.items()) if len(v) == 1}
assert temper_groups["Tempered_Generic_Armor_Tier3"] == "defensive"
assert "Tempered_Pet_Necro_InheritThorns_Tier3" not in temper_groups

# Subset the three client fonts to characters used by the localized panel.
from fontTools import subset
from fontTools.ttLib import TTFont
chars = set("".join(p.read_text("utf8") for p in (data/"panel-meta.json",
    data/"skills_zhCN.json",root/"src/desktop/web/panel.js")))
chars.update(chr(i) for i in range(32,127))
for role,sno in (("body",1300),("title",1302),("lore",171976)):
    font=TTFont(current / f"fonts/zhCN/{sno}.ttf", recalcTimestamp=False)
    sub=subset.Subsetter()
    sub.populate(text="".join(sorted(chars)))
    sub.subset(font)
    font.flavor="woff2"
    dest=io.BytesIO()
    font.save(dest)
    assets["font-"+role]=(dest.getvalue(),f"client/{build}/zhCN/{sno}")
catalog = json.loads((current / "catalog.json").read_bytes())
metadata = json.loads((data / "panel-meta.json").read_bytes())
by_id = {x["id"]:x for x in catalog if x["kind"]=="paragon"}
symbols = {}
for board in json.loads((current / "boards.json").read_bytes()).values():
    slots = metadata["boards"][board["key"]]["cells"]
    for cell, sno in zip(slots, board["cells"], strict=True):
        if not sno or sno == 681756:  # empty glyph socket has its own rim
            continue
        frame = by_id[sno]["frames"][0]
        if symbols.setdefault(cell,frame)!=frame:
            raise ValueError(f"Conflicting board symbols for {cell}")
for cell, frame in symbols.items():
    put("cell-"+str(cell),frame)
for legacy in ("tiles","frames","uniqueItem-1297148016"):
    assets.pop(legacy,None)
mercs = json.loads((root / "test/baselines/mercenary-11.json").read_bytes())["catalog"]
for member in mercs["members"]:
    for n in member["nodes"]:
        put("merc-"+str(n["skill"]["icon"]), n["skill"]["icon"])
for trigger in mercs["opportunities"]:
    put("merc-"+str(trigger["icon"]), trigger["icon"])
for key, frame in zip(("BountyHunter","ShieldBearer","BerserkerCrone","CursedChild"),
                      (3642488718,368947344,2084470855,4012941160)):
    put("merc-"+key, frame)
for name, frame in dict(hub=1918231416, base=3769819183, lit=1829110042,
                       mod=2954744883, modOn=3494649535, war=2565432137,
                       warOn=2924125076, choice=4041986327, choiceOn=785535586,
                       root=716658097, mercHub=1040999931, merc=3385991695,
                       mercOn=101115738, round=311870584, roundOn=2742074691,
                       plain=488009159, plainOn=3540327626, blue=1646049023,
                       blueOn=1925354498, rare=3072053352, rareOn=65907627,
                       legend=590215161, legendOn=3173514108, socket=3269412742,
                       socketOn=241918537).items():
    put("rim-"+name,frame)
for key in list(index):
    prefix, _, suffix = key.partition("-")
    if prefix in ("skill","glyph","war","hub","uniqueItem","rune","gem") and suffix.isdecimal() and int(suffix) in icons:
        put(key, int(suffix))
    if prefix == "class":
        put(key,next(x for x in catalog if x["kind"]=="class" and x["key"]==suffix)["frames"][0])
    if prefix == "item":
        # A planner aspect defines the slot but not the transmog.
        slot = "OffHandTotem" if suffix == "DruidOffhand" else suffix
        options = [x for x in catalog if x.get("slot")==slot and x["kind"]=="equipment"
                   and any(tag in x["key"] for tag in ("_Normal_", "_Magic_", "_Rare_")) and x["frames"]]
        sample = min(options,key=lambda x: ("_Normal_" not in x["key"],len(x["key"]),x["key"]))
        put(key,sample["frames"][0])
for key, texture in {"bg-Sorcerer":2537728,"bg-Barbarian":2528523,"board":1447773,"merc-field":1645965}.items():
    with Image.open(current / f"textures/{texture}.webp") as im:
        im.thumbnail((1500,1500))
        dest = io.BytesIO()
        im.save(dest,"WEBP",quality=90)
        assets[key] = (dest.getvalue(),f"client/{build}/{texture}")
# Portraits are independently authored. Refresh only the client tree backgrounds.
for hero in ("Druid","Rogue","Necromancer","Spiritborn","Paladin","Warlock"):
    assets["bg-"+hero] = ((current / "class-art" / f"tree{hero}.webp").read_bytes(),f"client/{build}/tree/{hero}")

# The shapeshift modifier's own frame is fully transparent. SkillTreeV2
# supplies the visible icon through Template_FormNode_* instead.
assets.pop("skill-3271654496", None)
for form, idle, claimed in (("Werewolf",1883061828,1184433650),
                            ("Werebear",1882295910,1449416724),
                            ("Human",2066675538,4278316288)):
    put("skill-"+form, idle)
    put("skill-"+form+"On", claimed)
result = bytearray()
index = {}
for key, (raw, origin) in assets.items():
    portrait = key.startswith("portrait-") and origin == "generated/portrait/" + key.removeprefix("portrait-")
    if not portrait and not origin.startswith(f"client/{build}/"):
        raise ValueError(f"Unexpected origin for {key}: {origin}")
    if key.startswith("font-"):
        assert raw.startswith(b"wOF2")
    else:
        assert raw.startswith((b"RIFF", b"\x89PNG"))
        with Image.open(io.BytesIO(raw)) as im:
            assert im.getbbox(), f"empty artwork: {key}"
    index[key] = [len(result), len(raw), origin]
    result.extend(raw)
print(len(index), len(result))
if args.write:
    with tempfile.TemporaryDirectory() as folder:
        pending = Path(folder)
        (pending / "temper-groups.json").write_text(json.dumps(temper_groups), encoding="utf8")
        (pending / "panel.pack").write_bytes(result)
        (pending / "panel-index.json").write_text(json.dumps(index), encoding="utf8")
        subprocess.run(["node", str(root / "scripts/assets/panel-assets.mjs"),
                        "--write", "--from", folder], check=True)
