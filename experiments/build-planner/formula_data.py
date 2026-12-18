"""Read formulas and tooltip bindings for the verified build only."""

import json
import re
import struct
from pathlib import Path

from client_archive import L, atlas, byname, cfg, crop, f, get, icons, loc, meta, t

build = cfg["build-name"]
if build != "74542_Win64Client_3_3_1":
    raise ValueError(build)
base = Path(__file__).parent
p = base / "library" / build / "current"


def read(k):
    return json.loads((p / (k + ".json")).read_bytes())


def u(b, j):
    return L(b[j : j + 4])


def block(b, j, stride):
    off, size = struct.unpack_from("<II", b, j)
    if size % stride or off + 16 + size > len(b):
        raise ValueError((j, size))
    return range(off + 16, off + 16 + size, stride)


def string(b, j):
    off, size = struct.unpack_from("<II", b, j)
    return b[16 + off : 16 + off + size].rstrip(b"\0").decode().strip()


def h(s):
    out = 0
    for v in s.lower().encode():
        out = (out * 33 + v) & 0xFFFFFFFF
    return out


b = meta(byname[20, "PowerFormulaTables"])
tables = [list(struct.unpack_from("<151f", b, j + 1024)) for j in block(b, 96, 1628)]
assert abs(tables[34][5] - 1.45) < 1e-5
names = {i: n for g, i, n in t if g == 29}
client = json.loads((base / "client.json").read_bytes())
rewards = read("rewards")
ids = {
    rewards[str(n["reward"])]["power"]
    for tree in read("trees").values()
    for n in tree["nodes"]
    if n["reward"]
}
ids.update(
    u(meta(i), 40) for g, i, n in t if g == 141 and n.startswith("MercenaryClass_")
)
ids.update(x["id"] for x in read("catalog") if x["kind"] == "expertise")
ids.update(client["sources"][k]["sno"] for k in client["skills"])
for i in read("planner")["nodes"]:
    node = meta(int(i))
    k = u(node, 40)
    if k in names:
        ids.add(k)
for i in list(ids):
    if names[i].startswith("Sorcerer_"):
        k = byname.get((29, names[i].replace("Sorcerer_", "Sorcerer_Enchantment_")))
        if k:
            ids.add(k)
ids.update(
    i
    for i, n in names.items()
    if n.startswith("ParagonGlyph_") or n == "SystemsTuningGlobals"
)
mechanics = {}
for i, n in names.items():
    if re.fullmatch(
        r"Druid_Passive_(Deer|Eagle|Wolf|Snake)_0[1-4]|Necromancer_.*_Passive_Sacrifice|Paladin_Oath_\w+|Warlock_ClassMechanic_[A-Za-z]+|Rogue_Talent_Mechanic_T1_N[123]|Spiritborn_Talent_(Sky|Forest|Soil|Plains)_[1234]",
        n,
    ):
        info = loc("Power_" + n)
        if info.get("desc"):
            mechanics[n] = info.get("name", n)
            ids.add(i)
art = p / "class-art"
art.mkdir(exist_ok=True)
for key in mechanics:
    i = byname[29, key]
    frame = next(
        (v for v in struct.unpack_from("<4I", meta(i), 2880) if v and v in icons), None
    )
    if frame:
        crop(frame).save(art / (key + ".webp"), quality=90)
for key, portrait in {
    "Druid": 1912522,
    "Rogue": 1906806,
    "Necromancer": 1906783,
    "Spiritborn": 2644159,
    "Paladin": 2420593,
    "Warlock": 2434581,
}.items():
    for tag, ident in (
        ("tree", byname[44, "2DUI_SkillTreeBackgroundMiddle_" + key]),
        ("hero", portrait),
    ):
        im = atlas(ident).copy()
        im.thumbnail((1080, 1080))
        im.save(art / (tag + key + ".webp"), quality=89)
powers = {}
while ids:
    i = ids.pop()
    n = names[i]
    if n in powers:
        continue
    b = meta(i)
    text = {
        k: v
        for k, v in loc("Power_" + n).items()
        if k in ("desc", "rankup_desc") or k.endswith("_Description")
    }
    sf = [string(b, j + 8) for j in block(b, 3000, 32)]
    # Some rendered ternaries lose parentheses. Require the compiled select/add pair.
    for index, j in enumerate(block(b, 3000, 32)):
        if re.search(r"1\s*\+\s*(?:SF_\d+|Mod\.\w+)\s*\?", sf[index]):
            ops = list(block(b, j + 24, 4))
            if any(u(b, k) == 16 and u(b, k + 4) == 11 for k in ops[:-1]):
                sf[index] = re.sub(
                    r"1\s*\+\s*((?:SF_\d+|Mod\.\w+)\s*\?\s*SF_\d+\s*:\s*0)\b",
                    r"1 + (\1)",
                    sf[index],
                )
    attrs = {
        "Cooldown Time": string(b, 784),
        "Recharge Time": string(b, 720),
        "Combat Effect Chance": string(b, 528),
    }
    costs = list(block(b, 608, 104))
    if costs:
        attrs["Resource Cost"] = string(b, costs[0] + 16)
    for offset, stride, types in [
        (2976, 592, {"buffduration": 24, "dotdps": 248, "dot": 248, "shield": 520}),
        (3016, 568, {"payload": 32, "fortified": 240, "heal": 384}),
    ]:
        shift = 8 if offset == 3016 else 0
        records = {u(b, j + shift): j + shift for j in block(b, offset, stride)}
        for kind, arg in re.findall(r"\{(\w+):([\w ]+)\}", " ".join(text.values())):
            if kind.lower() in types and h(arg) in records:
                j = records[h(arg)]
                v = string(b, j + types[kind.lower()])
                if kind.lower() == "dot":
                    v = f"({v})*({string(b, j + 24)})"
                attrs[kind + ":" + arg] = v
    if n == "Necromancer_BonePrison":
        for j in block(b, 3120, 112):
            if u(b, j) == h("BoneWall"):
                attrs["pet_health:BoneWall"] = (
                    "Round(PlayerHealthMax() * (" + string(b, j + 56) + "))"
                )
    mods = {u(b, j + 8): u(b, j) for j in block(b, 3032, 96)}
    powers[n] = {"sf": sf, "attrs": attrs, "text": text, "mods": mods}
    for other in re.findall(r"PowerTag\.(\w+)\.", " ".join(sf)):
        if (29, other) in byname and other not in powers:
            ids.add(byname[29, other])
aff = read("affixes")
records = {v["record"] for v in client["items"].values()} | {
    x["key"]
    for x in read("catalog")
    if x["kind"] == "equipment"
    and "_Unique_" in x["key"]
    and x["hero"]
    and x["affixes"]
}
items = {}
for x in read("catalog"):
    if x["key"] not in records | {"Talisman_Charm_Unique_Pants_Unique_Generic_100"}:
        continue
    for k in x.get("affixes", []):
        key = aff[str(k)]["key"]
        if not (key.startswith(x["key"]) or x["kind"] in ("charm", "seal")):
            continue
        desc = loc("Affix_" + key).get("Desc")
        if not desc:
            continue
        b = meta(k)
        items[x["key"]] = {
            "key": key,
            "raw": desc,
            "static": [struct.unpack_from("<f", b, j)[0] for j in block(b, 216, 4)],
            "rollIds": [u(b, j + 16) for j in block(b, 200, 104)],
            "rolls": [string(b, j + 40) for j in block(b, 200, 104)],
        }
        break
# Recover malformed decimals from compiled range operands.
for item in items.values():
    for idx, expr in enumerate(item["rolls"]):
        if "0.11.666" not in expr:
            continue
        buf = meta(byname[104, item["key"]])
        ops = list(block(buf, list(block(buf, 200, 104))[idx] + 56, 4))
        if len(ops) == 9 and [u(buf, ops[i]) for i in (0, 2, 4, 6, 7, 8)] == [
            6,
            6,
            6,
            1,
            104,
            0,
        ]:
            params = [struct.unpack_from("<f", buf, ops[i])[0] for i in (1, 3, 5)]
            item["rolls"][idx] = (
                f"FloatRandomRangeWithIntervalUniqueAffixPityBonus({int(params[0])}, {params[1]:f}, {params[2]:f})"
            )
# Requirement records reference separate client formulas. Preserve the original
# expression so panel position can change without re-extracting the archive.
requirements = {i: n for g, i, n in t if g == 124}


def gates(b, offset):
    result = []
    for j in block(b, offset, 4):
        ref = u(b, j)
        if ref not in requirements:
            continue
        req = meta(ref)
        for pos in block(req, 32, 40):
            expr = string(req, pos + 16)
            if not expr:
                raise ValueError(ref)
            result.append({"id": ref, "attr": u(req, pos), "expr": expr})
    return result


raw = meta(byname[20, "AttributeFormulas"])
formulas = {}
for j in block(raw, 96, 280):
    label = raw[j : j + 256].split(b"\0")[0].decode()
    if label.startswith("Paragon"):
        entries = list(block(raw, j + 272, 48))
        if len(entries) == 1:
            formulas[h(label)] = {"name": label, "expr": string(raw, entries[0] + 24)}
# Resolve from the equipped item's actual affix list. AttributeFormulas also
# contains a similarly named legacy curve, but this record has no curve key.
grandfather = next(x for x in read("catalog") if x["key"] == "2HSword_Unique_Generic_001")
all_stats, = [i for i in grandfather["affixes"]
              if aff[str(i)]["key"] == "UBERUNIQUE_CoreStats_All_Grandfather"]
source = meta(all_stats)
row, = block(source, 200, 104)
ops = [u(source, pos) for pos in block(source, row + 56, 4)]
base_stats = int(string(source, row + 40))
if (u(source, row + 16) != 8 or u(source, row + 64) != 0xFFFFFFFF or
        ops != [6, struct.unpack("<I", struct.pack("<f", base_stats))[0], 0]):
    raise ValueError("Grandfather is no longer a constant all-stat roll")

thorns_id = byname[104, "S04_Thorns"]
source = meta(thorns_id)
row, = block(source, 200, 104)
if u(source, row + 16) != 373 or u(source, row + 64) != h("GearAffix_Thorns"):
    raise ValueError("Unexpected flat thorns binding")
curve, = [pos for pos in block(raw, 96, 280) if raw[pos:pos+17] == b"GearAffix_Thorns" + bytes(1)]
tier = max((pos for pos in block(raw, curve + 272, 48) if u(raw, pos) <= 900),
           key=lambda pos: u(raw, pos))
expr = string(raw, tier + 24)
if expr != "(79 + (FloatRandomRangeWithInterval(21,1,21)))/100":
    raise ValueError(expr)
bastion = "Spiritborn_Talent_Forest_4"
source = meta(byname[29, bastion])
opcodes = [[u(source, k) for k in block(source, j + 24, 4)] for j in block(source, 3000, 32)]
if (powers[bastion]["sf"] != ["0.3 * sLevel", "0.2",
        "Thorns_Flat + Thorns_Flat_Unscaled_By_Player_Health", "ToPlayerDmgNum(SF_0)"]
        or opcodes[3] != [5, 6, 0, 0, 0, 1, 18, 0]):
    raise ValueError("Unexpected Bastion conversion")
# 74542: first globals subrecord starts after the 8-byte pointer list.
# ToPlayerDmgNum and TableHealthToFlat multiply by the same scale that
# TableHealthFromFlat divides by. The level table uses one-based rows.
glob = meta(byname[21, "globals"])
root = block(glob, 32, 8).start + 8
scaling_id = byname[20, "LevelScaling"]
scaling = meta(scaling_id)
rows = block(scaling, 96, 212)
scalar = struct.unpack_from("<f", glob, root + 0xa50)[0]
if (u(glob, root + 8) != 0x15d22d2b or scalar != 50
        or struct.pack("<II", 20, scaling_id) not in get(f["GlobalSNO.dat"])
        or u(scaling, 16) != scaling_id or len(rows) != 200
        or any(u(scaling, j) != level for level, j in enumerate(rows, 1))):
    raise ValueError("Unexpected player damage scaling layout")
flat_stats = {
    "playerDamage": {"base": scalar, "table": scaling_id,
                     "byLevel": [struct.unpack_from("<f", scaling, j + 4)[0] for j in rows]},
    "all": {"item": grandfather["key"], "affix": all_stats, "value": base_stats},
    "thorns": {"affix": aff[str(thorns_id)]["key"], "threshold": u(raw, tier),
               "expr": expr, "level": string(meta(thorns_id), row + 80)},
}
assert u(glob, 780) == 150
# Inferred globals layout, restricted to this build.
budget = dict(
    zip(
        [
            "MagicOffensive",
            "MagicDefensive",
            "RareMinorOffensive",
            "RareMinorDefensive",
            "RareMajorOffensive",
            "RareMajorDefensive",
            "GlyphStatBonusRare",
        ],
        [
            round(struct.unpack_from("<f", glob, pos)[0], 7)
            for pos in (716, 720, 724, 728, 732, 736, 748)
        ],
        strict=True,
    )
)
budget["GlyphThresholdBonusRare"] = round(struct.unpack_from("<f", glob, 752)[0], 7)
budget["NodeLegendary"] = round(struct.unpack_from("<f", glob, 740)[0], 7)
node_stats = {}
node_gates = {}
glyph_gates = {}
node_power = {}
for i in read("planner")["nodes"]:
    node = meta(int(i))
    extra = [u(node, j) for j in block(node, 72, 4)]
    node_stats[i] = [
        {
            "attr": u(node, j),
            "bonus": index in extra,
            **(
                formulas[u(node, j + 48)]
                if u(node, j + 48) != 0xFFFFFFFF
                else {"name": "inline", "expr": string(node, j + 24)}
            ),
        }
        for index, j in enumerate(block(node, 56, 88))
    ]
    node_gates[i] = gates(node, 88)
    k = u(node, 40)
    if k in names:
        node_power[i] = names[k]
glyph_power = {}
glyph_params = {}
glyph_classes = {}
labels = {i: n for g, i, n in t if g == 112}
for x in read("catalog"):
    if x["kind"] != "glyph":
        continue
    b = meta(x["id"])
    glyph_classes[x["id"]] = [
        index
        for index, slot in enumerate((0, 2, 1, 3, 4, 5, 6, 7))
        if u(b, 52 + 4 * slot)
    ]
    for j in block(b, 96, 4):
        source = meta(u(b, j))
        glyph_params.setdefault(x["id"], []).append(
            {
                "id": u(b, j),
                "key": labels[u(b, j)],
                "target": u(source, 40),
                **formulas.get(u(source, 88), {}),
                "params": struct.unpack_from("<3f", source, 92),
            }
        )
        glyph_gates.setdefault(x["id"], []).extend(gates(source, 56))
        k = u(source, 104)
        if k in names:
            glyph_power[x["id"]] = names[k]
for key in sorted(
    set(
        re.findall(
            r"Affix\.(\w+)\.", " ".join(s for rec in powers.values() for s in rec["sf"])
        )
    )
):
    if (104, key) in byname and key not in items:
        buf = meta(byname[104, key])
        items[key] = {
            "key": key,
            "raw": "",
            "static": [struct.unpack_from("<f", buf, j)[0] for j in block(buf, 216, 4)],
            "rolls": [],
        }
reputation = {}
for group, ident, name in t:
    if group == 105 and name.startswith(("Warplans_", "Mercenary_")):
        buf = meta(ident)
        points = [u(buf, j) for j in block(buf, 40, 24)]
        reputation[name.lower()] = points
buf = meta(byname[20, "SimpleScalarFormulas"])
costs = {
    buf[j : j + 256].split(b"\0")[0].decode(): string(buf, j + 272)
    for j in block(buf, 96, 296)
}
activities = loc("WarPlansActivityTooltips")
result = {
    "mechanics": mechanics,
    "reputation": reputation,
    "costs": costs,
    "nodeStats": node_stats,
    "budget": budget,
    "glyphSteps": [u(glob, j) for j in block(glob, 792, 4)],
    "nodeGates": node_gates,
    "glyphGates": glyph_gates,
    "warInfo": {
        k: v
        for k, v in activities.items()
        if k.endswith(("RequirementsText", "ProgressionText"))
    },
    "mercInfo": {
        n.split("_")[-1]: loc(n)
        for g, i, n in t
        if g == 42 and n.startswith("Mercenary_MercenaryClass_")
    },
    "flatStats": flat_stats,
    "gearRefs": {
        x["key"]: {
            "id": x["id"],
            "affixes": [aff[str(k)]["key"] for k in x.get("affixes", [])],
        }
        for x in read("catalog")
        if x["key"] in records
    },
    "nodePower": node_power,
    "glyphPower": glyph_power,
    "glyphClasses": glyph_classes,
    "glyphParams": glyph_params,
    "tables": tables,
    "powers": powers,
    "items": items,
    "keys": {i: n for i, n in names.items() if n in powers},
}
for code in (
    "Sorc04",
    "Barb01",
    "Druid01",
    "Rogue01",
    "Necro01",
    "Spirit01",
    "Pala01",
    "Warlock01",
):
    for i in [1, 2, 3]:
        key = f"Talisman_SetPower_{code}_0{i}"
        if (104, key) not in byname:
            continue
        b = meta(byname[104, key])
        items[key] = {
            "key": key,
            "raw": loc("Affix_" + key)["Desc"],
            "static": [struct.unpack_from("<f", b, j)[0] for j in block(b, 216, 4)],
            "rollIds": [u(b, j + 16) for j in block(b, 200, 104)],
            "rolls": [string(b, j + 40) for j in block(b, 200, 104)],
        }
for key in ["Rune_Condition_OnMove", "Rune_Effect_CritBuff"]:
    b = meta(byname[29, "Power_" + key])
    result.setdefault("runes", {})[key] = [string(b, j + 8) for j in block(b, 3000, 32)]
(p / "formula.json").write_text(
    json.dumps(result, ensure_ascii=False, allow_nan=False), encoding="utf8"
)
print(len(powers), len(items), len(tables))
