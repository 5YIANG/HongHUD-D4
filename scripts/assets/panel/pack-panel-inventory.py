"""Refresh the desktop panel artwork from the read-only client and local exports."""
import argparse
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
from client_archive import cfg, crop, icons, d, atlas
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
    crop(frame).save(dest, "WEBP", lossless=True)
    assets[key] = (dest.getvalue(), f"client/{build}/{icons[frame][0]}/{frame}")


# Compact inventory frames. The padded variants in the same atlas have different UVs.
for name, frame in dict(common=3351808818, magic=1362789514, rare=2981962611,
                        legendary=144632516, unique=3483999424, mythic=3713760855,
                        set=34636341).items():
    assert icons[frame][0] == 48489 and crop(frame).size == (138, 216)
    put("inventory-" + name, frame)
put("inventory-socket", 376327111)
put("inventory-stone", 2378938754)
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
    tiles.save(dest,"WEBP",lossless=True)
    assets["tooltip-"+grade] = (dest.getvalue(), f"client/{build}/{texture}")
for part, frame in dict(tl=4146987251,tr=3713853190,bl=1477700437,br=1526734248,
                        top=3758777576,bottom=1764126282,left=3780277120,right=202353459,
                        divider=4137763948,greater=2484882547,bullet=3978023528,
                        transfiguration=1931182487,masterwork=4243918861,
                        enhanced=3898583345,temper=416022053,aspect=3759295089,
                        base=1927892788).items():
    put("card-"+part,frame)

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
        (pending / "panel.pack").write_bytes(result)
        (pending / "panel-index.json").write_text(json.dumps(index), encoding="utf8")
        subprocess.run(["node", str(root / "scripts/assets/panel-assets.mjs"),
                        "--write", "--from", folder], check=True)
