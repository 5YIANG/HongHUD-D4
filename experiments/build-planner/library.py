"""Export local game assets by numeric id. See README for the verified client build."""

import json
import re
import struct
import sys
from collections import Counter, defaultdict
from functools import lru_cache
from pathlib import Path

from client_archive import (
    L,
    atlas,
    byname,
    cfg,
    d,
    f,
    frames,
    get,
    icons,
    idx,
    loc,
    meta,
    records,
    t,
    textures,
    translate,
)

base = Path(__file__).resolve().parent
build = cfg["build-name"]
if not re.fullmatch(r"[a-zA-Z0-9_.-]+", build) or not build[0].isdigit():
    raise ValueError(build)
if build != "74542_Win64Client_3_3_1":
    raise ValueError("Recheck layouts and season for " + build)
root = base / "library" / build / "current"


def safe(path):
    if (
        path.resolve().is_relative_to(d)
        or not path.resolve().is_relative_to(base)
        or path.is_symlink()
        or (path.is_file() and path.stat().st_nlink != 1)
    ):
        raise ValueError(path)
    path.parent.mkdir(parents=True, exist_ok=True)
    return path


def write(path, obj):
    safe(root / path).write_text(
        json.dumps(obj, ensure_ascii=False, separators=(",", ":")), encoding="utf8"
    )


def read(path):
    return json.loads((root / path).read_text(encoding="utf8"))


types = {i: n for g, i, n in t if g == 98}
classes = {i: n for g, i, n in t if g == 74 and n != "Axe Bad Data"}
names = {i: n for g, i, n in t if g == 44}


def valid(b, start, end):
    return [u for j in range(start, end, 4) if (u := L(b[j : j + 4])) and u in icons]


@lru_cache(None)
def actor_icon(i):
    if not i or i == 4294967295:
        return 0
    b = meta(i)
    for j in (3360, 3368, 3728):
        u = L(b[j : j + 4])
        if (
            u
            and u in icons
            and (j == 3360 or names.get(icons[u][0], "").startswith("2DInventory"))
        ):
            return u
    return 0


def scan():
    rows = {}
    fails = {}
    for g, i, n in t:
        if g not in [73, 29, 111, 106, 74, 108, 170, 109] or n == "Axe Bad Data":
            continue
        if g == 73 and not in_scope(g, n):
            continue
        if g == 29 and (not n.strip() or old(n)):
            continue
        r = rows[str(i)] = {"group": g, "key": n}
        try:
            b = meta(i)
            if g == 73:
                r["type"] = types.get(L(b[28:32]), "unknown")
                r["variants"] = [L(b[j : j + 4]) for j in range(376, 440, 4)]
                r["actor"] = L(b[24:28])
                r["direct"] = L(b[440:444])
                u = [r["direct"]] + r["variants"]
                if not any(x and x in icons for x in u) and r["actor"] not in (
                    0,
                    4294967295,
                ):
                    u.append(actor_icon(r["actor"]))
                r["affixes"] = [
                    x
                    for j in range(632, len(b), 4)
                    if (x := L(b[j : j + 4])) in affixes
                ]
            elif g == 29:
                u = [L(b[j : j + 4]) for j in range(2880, 2896, 4)]
            elif g == 111:
                u = [L(b[28:32]), L(b[32:36])]
            elif g == 106:
                u = [L(b[28:32])]
            elif g == 108:
                u = [L(b[24:28])]
            elif g == 170:
                u = [L(b[72:76]), L(b[80:84])]
            else:
                u = []
            r["frames"] = list(dict.fromkeys(x for x in u if x and x in icons))
            unknown = [x for x in u if x and x not in icons and x != 4294967295]
            if unknown:
                r["unknown"] = unknown
        except (KeyError, ValueError, OSError) as exc:
            fails[i] = (
                "encrypted"
                if exc.args
                and isinstance(exc.args[0], bytes)
                and exc.args[0].startswith(b"E")
                else str(exc)
            )
    rows = dict(scope(rows))
    write("scan.json", rows)
    write("read_errors.json", {i: e for i, e in fails.items() if str(i) in rows})
    print(len(rows), len(fails), flush=True)


affixes = {i: n for g, i, n in t if g == 104}


def category(n):
    if n.lower().startswith("2dinventory"):
        return "inventory"
    if not n.startswith("2D"):
        return
    for key, pat in [
        ("tooltip", "Tooltip|ItemQuality|ItemRarity|ItemCard"),
        ("class", "ClassIcons"),
        ("expertise", "Expertise"),
        ("talisman", "Talisman|Charm"),
        ("war", "Warplans|WarFronts"),
        ("merc", "Mercenary|Merc_|MercPortrait"),
        ("paragon", "Paragon|Glyph"),
        ("skills", "SkillTree|Skills|Talent|SkillCategor"),
        (
            "mechanics",
            "Arsenal|Enchan|BookOf|SpiritHall|SpiritBoon|SoulShard|Specialization|ClassMechanic|Oaths|WeaponMaster|NecromancerArmy|DruidSpirit|SpiritbornMechanic|Warlock(?:_02|_Background)?$|SpiritbornSpirit|Spiritborn_Hall|WarlockShard",
        ),
        ("gear", "Socket|Inventory|Gems|ItemAffix|CodexOfPower|Aspect_"),
    ]:
        if re.search(pat, n, re.IGNORECASE):
            return key


def images():
    rows = read("scan.json")
    requested = set()
    for x in rows.values():
        if x["group"] in (29, 73, 111, 170, 106, 108):
            requested.update(x.get("frames", []))
    requested.add(3903895450)  # HongHUD war plan minimap frame
    selected = {
        i: category(n)
        for i, n in names.items()
        if category(n)
        and category(n) != "inventory"
        and not old(n)
        and not re.search(
            "BP_|_S10|Seasonal_|Bundle|Store_|Tutorial|Mercenary_Overview|Citadel|Butcher",
            n,
            re.IGNORECASE,
        )
    }
    for u in requested:
        if u in icons and (names.get(icons[u][0], "").startswith("2D") or u > 65535):
            selected.setdefault(
                icons[u][0], category(names.get(icons[u][0], "")) or "linked"
            )
    sprites = defaultdict(dict)
    for u, (i, j) in frames():
        if (
            i in selected
            and u
            and icons[u] == (i, j)
            and (selected[i] not in ("inventory", "linked") or u in requested)
        ):
            sprites[i][u] = j
    failures = {}
    manifest = {}
    tex = {}
    for i, kind in sorted(selected.items(), key=lambda it: it[1]):
        n = names[i]
        rec = tex[i] = {"key": n, "category": kind, "count": len(sprites[i])}
        try:
            if i not in textures:
                raise ValueError("no global metadata")
            if f.get("payload/" + str(i)) not in idx:
                raise ValueError("no local payload")
            size = struct.unpack_from("<HH", textures[i], 20)
            rec["size"] = size
            if kind not in ("inventory", "linked"):
                file = f"textures/{i}.webp"
                if not (root / file).exists():
                    atlas(i).save(safe(root / file), lossless=True, method=0)
                rec["file"] = file
            for u, j in sprites[i].items():
                coords = struct.unpack_from("<4f", textures[i], j + 4)
                x, y, r, b = (round(z * w) for z, w in zip(coords, size * 2))
                if not (0 <= x < r <= size[0] and 0 <= y < b <= size[1]):
                    failures["frame:" + str(u)] = "invalid coordinates"
                    continue
                file = f"frames/{u}.webp"
                if not (root / file).exists():
                    if (x, y, r, b) == (0, 0, *size) and rec.get("file"):
                        file = rec["file"]
                    else:
                        atlas(i).crop((x, y, r, b)).save(
                            safe(root / file), lossless=True, method=0
                        )
                manifest[u] = [i, x, y, r - x, b - y, file]
        except (ValueError, KeyError, OSError, struct.error) as exc:
            failures["texture:" + str(i)] = str(exc)
    write("textures.json", tex)
    write("frames.json", manifest)
    write("image_errors.json", failures)
    print(
        "textures",
        len(tex),
        "frames",
        len(manifest),
        "failures",
        len(failures),
        flush=True,
    )


def languages():
    import gzip

    rows = read("scan.json")
    wanted = {r["key"].lower() for r in rows.values()}
    wanted.update(
        affixes[a].lower() for r in rows.values() for a in r.get("affixes", [])
    )

    def include(n):
        if n == "Season_Season " + str(CURRENT_SEASON):
            return True
        if n in [
            "General",
            "FrontEnd",
            "FontIconTranslation",
            "Hero",
            "SkillTags",
            "WeaponExpertise",
        ]:
            return True
        if n.split("_", 1)[-1].lower() in wanted:
            return True
        if old(n) or exclude(n):
            return False
        return n.startswith(
            (
                "ItemType_",
                "ParagonGlyphAffix_",
                "SetItemBonus_",
                "GenericSkillTree_",
                "SkillTree",
                "Warplan",
                "Mercenary",
                "Rune",
                "Talisman",
                "Equipment",
                "Tooltip",
                "ClassMechanic",
                "Inventory",
                "Affix_Talisman_",
                "Power_Sorcerer_Enchantment",
                "Power_ParagonGlyph_",
                "Power_Talisman_",
                "Affix_legendary_",
            )
        )

    ids = {i: n for g, i, n in t if g == 42 and include(n)}
    write("string-ids.json", ids)
    summary = {}
    errors = {}
    for path in sorted(f):
        m = re.fullmatch(r"StringList-Text-([a-z]{2}[A-Z]{2})\.dat", path)
        if not m:
            continue
        code = m[1]
        entries = {}
        short = {}
        try:
            for i, b in records(get(f[path]), 0):
                if i not in ids:
                    continue
                try:
                    row = translate(b)
                except (ValueError, struct.error) as exc:
                    errors[f"{code}/{i}"] = str(exc)
                    continue
                if ids[i] in ("General", "FrontEnd", "FontIconTranslation"):
                    row = {
                        k: v
                        for k, v in row.items()
                        if k.startswith(("PlayerClass", "ClassIcon_"))
                        or k in {n + "Title" for n in classes.values()}
                    }
                if not row:
                    continue
                entries[i] = row
                label = row.get("Name") or row.get("name") or row.get("Title")
                if label:
                    short[i] = label
            file = f"locales/{code}"
            safe(root / (file + ".json.gz")).write_bytes(
                gzip.compress(
                    json.dumps(
                        entries, ensure_ascii=False, separators=(",", ":")
                    ).encode(),
                    compresslevel=2,
                    mtime=0,
                )
            )
            short["classes"] = {
                n: entries.get(byname[42, "FrontEnd"], {}).get(n + "Title", n)
                for n in classes.values()
            }
            write(file + ".names.json", short)
            summary[code] = {
                "lists": len(entries),
                "names": len(short) - 1,
                "fields": sum(len(x) for x in entries.values()),
            }
        except (ValueError, KeyError, OSError) as exc:
            errors[code] = str(exc)
    write("languages.json", summary)
    write("language_errors.json", errors)
    print(len(summary), "languages;", len(errors), "errors")


def namehash(s):
    u = 0
    for c in s.encode("ascii"):
        u = (u * 33 + c) & 0xFFFFFFFF
    return u


def layouts(rows):
    import struct

    trees = {}
    boards = {}
    rewards = {}
    for tag in ["SkillTreeRewards", "Warplans_SkillTreeRewards"]:
        b = meta(byname[20, tag])
        for off in range(16 + L(b[96:100]), len(b), 284):
            key = b[off : off + 256].split(b"\0")[0].decode()
            kind, power, modifier, ranks = struct.unpack_from("<4I", b, off + 260)
            rewards[namehash(key.lower())] = {
                "key": key,
                "kind": kind,
                "power": power,
                "modifier": modifier,
                "ranks": ranks,
            }
    for g, i, n in t:
        if n == "Axe Bad Data":
            continue
        if g == 108:
            b = meta(i)
            side = L(b[28:32])
            j = 16 + L(b[40:44])
            cells = [
                x if x != 4294967295 else None
                for x in struct.unpack_from(f"<{side * side}I", b, j)
            ]
            if len(cells) * 4 != L(b[44:48]) or any(
                x and rows[str(x)]["group"] != 106 for x in cells
            ):
                raise ValueError(n)
            boards[i] = {"key": n, "side": side, "cells": cells}
        if g != 39:
            continue
        b = meta(i)

        def block(k, stride, b=b, n=n):
            off, size = struct.unpack_from("<II", b, k)
            if size % stride:
                raise ValueError(n)
            return range(16 + off, 16 + off + size, stride)

        nodes = []
        edges = []
        for j in block(64, 88):
            key, reward, _aux, x, y, level = struct.unpack_from("<IIIffI", b, j)
            nodes.append(
                {
                    "id": key,
                    "reward": None if reward == 4294967295 else reward,
                    "x": x,
                    "y": y,
                    "level": level,
                }
            )
        for j in block(80, 32):
            a, z, u, v = struct.unpack_from("<4I", b, j)
            if nodes[a]["id"] != u or nodes[z]["id"] != v:
                raise ValueError((n, a, z, u, v))
            edges.append([a, z])
        trees[i] = {"key": n, "nodes": nodes, "edges": edges}
    write("trees.json", trees)
    write("boards.json", boards)
    write("rewards.json", rewards)


CURRENT_SEASON = 16


# A historical prefix may still identify a permanent unique referenced by a current Charm.
def old(n):
    return any(
        int(v) != CURRENT_SEASON
        for v in re.findall(r"(?:^|_)(?:S|Season_?)(\d{1,2})(?:_|$)", n, re.IGNORECASE)
    )


def exclude(n):
    return not n.strip() or re.search(
        r"(?:^|_)(?:zzold|old|deprecated|legacy|npc\w*|qa|qst|quest|dummy|prototype|test\w*|debug|temp\w*|pvp[a-z]?|tradingtestitem|cosmetic|stor\d+|crafted|gambling|rarespawn|merc|boost|placeholder|fake\w*)(?:_|$)",
        n,
        re.IGNORECASE,
    )


def in_scope(g, n):
    if exclude(n):
        return False
    if g == 73:
        if old(n) and not (
            n.startswith("Talisman_Charm_Unique_")
            or (73, "Talisman_Charm_Unique_" + n) in byname
        ):
            return False
        if not (
            n.startswith(("Rune_", "Runeword_", "Talisman_", "Gem_", "OWCSMP_"))
            or re.search(r"_(?:Unique|Magic|Normal|Rare|Legendary|Mythic)(?:_|$)", n)
        ):
            return False
        label = loc("Item_" + n).get("Name", "").strip()
        return bool(label) and not re.search(
            r"DNS|\[PH|^PH\b|^test|\[wip|占位|测试", label, re.IGNORECASE
        )
    return not old(n)


def scope(rows):
    trees = read("trees.json")
    rewards = read("rewards.json")
    powers = {
        str(rewards[str(x["reward"])]["power"])
        for tr in trees.values()
        for x in tr["nodes"]
        if x["reward"] is not None
    }
    nodes = {str(v) for tr in read("boards.json").values() for v in tr["cells"] if v}
    for i, r in rows.items():
        n = r["key"]
        g = r["group"]
        if g == 29:
            if i in powers or (
                in_scope(g, n)
                and n.startswith(tuple(cls + "_" for cls in classes.values()))
                and re.search(
                    "Expertise|Enchant|Specialization|SpiritHall|SpiritBoon|Oath|Arsenal|Golem|Skeleton|Shard|BookOf",
                    n,
                )
            ):
                yield i, r
        elif g == 106:
            if i in nodes:
                yield i, r
        elif g == 73:
            if r.get("type") in GEAR | {
                "ConditionRune",
                "EffectRune",
                "Rune",
                "Gem",
                "Charm",
                "HoradricSeal",
            } and in_scope(g, n):
                yield i, r
        elif in_scope(g, n):
            yield i, r


GEAR = {
    "GearItem",
    "Mace",
    "Mace2H",
    "Mace2HDruid",
    "Sword",
    "Sword2H",
    "Axe",
    "Axe2H",
    "Staff",
    "Scythe",
    "Scythe2H",
    "Dagger",
    "DaggerOffHand",
    "Polearm",
    "Wand",
    "Bow",
    "Crossbow",
    "Crossbow2H",
    "Focus",
    "OffHandTotem",
    "ChestArmor",
    "Helm",
    "Legs",
    "Boots",
    "Gloves",
    "Shield",
    "Ring",
    "Amulet",
    "FocusBookOffHand",
    "Glaive",
    "Quarterstaff",
    "StaffDruid",
    "StaffSorcerer",
    "Amazon_Spear",
    "Amazon_Shield",
    "ShieldHTH",
    "Flail",
    "Sword_Phase_Blade",
    "Axe_Berserker_Axe",
}
ALIASES = {"Barbarian": "Barb", "Sorcerer": "Sorc", "Necromancer": "Necro"}


def audit():
    rows = read("scan.json")
    files = read("frames.json")
    tex = read("textures.json")
    rewards = read("rewards.json")
    stringids = {key.lower(): int(i) for i, key in read("string-ids.json").items()}
    data = []
    missing = []
    stats = {}
    tree_totals = {}
    tree_ids = set()
    used = set()

    def add(kind, key, id, us, lang=None, cls="", reason="", **kw):
        available = [v for v in us if str(v) in files]
        used.update(available)
        item = dict(
            kind=kind,
            key=key,
            id=id,
            frames=available,
            locale=stringids.get((lang or "").lower()),
            hero=cls,
            **kw,
        )
        if not available:
            item["reason"] = reason or "no-reference"
            missing.append(item)
        data.append(item)

    for i, n in classes.items():
        u = namehash("ClassIcon_" + ALIASES.get(n, n))
        add("class", n, i, [u], cls=n)
    for tree in read("trees.json").values():
        n = tree["key"].removesuffix("_NEW")
        kind = (
            "merc"
            if n.startswith("Mercenary_")
            else "war"
            if n.startswith("Warplans_")
            else "skills"
        )
        linked = [
            rewards[str(x["reward"])] for x in tree["nodes"] if x["reward"] is not None
        ]
        powers = sorted({v["power"] for v in linked})
        tree_ids.update(powers)
        count = 0
        for p in powers:
            r = rows[str(p)]
            add(
                kind,
                r["key"],
                p,
                r["frames"],
                "Power_" + r["key"],
                n if kind == "skills" else "",
                tree=n,
            )
            count += bool(data[-1]["frames"])
        tree_totals[n] = {
            "kind": kind,
            "nodes": len(tree["nodes"]),
            "edges": len(tree["edges"]),
            "linked": len(linked),
            "powers": len(powers),
            "withIcon": count,
        }
    for i, r in rows.items():
        g = r["group"]
        key = r["key"]
        ty = r.get("type")
        us = r.get("frames", [])
        id = int(i)
        if not key.strip():
            continue
        if g == 73:
            # Build 74542 has two copies of the same charm text. Only the
            # pants-derived record carries both artwork and a power.
            replacement = rows.get("2584017", {})
            if (
                id == 2393546
                and not us and not r.get("affixes") and not r.get("unknown")
                and 1332695357 in replacement.get("frames", [])
                and 578775 in replacement.get("affixes", [])
            ):
                continue
            kind = (
                "equipment"
                if ty in GEAR
                else {
                    "ConditionRune": "rune",
                    "EffectRune": "rune",
                    "Rune": "rune",
                    "Gem": "gem",
                    "Charm": "charm",
                    "HoradricSeal": "seal",
                }.get(ty)
            )
            if not kind:
                continue
            # Character variant pairs use the order of the eight hero SNOs in CoreTOC.
            variants = {
                cls: list(
                    dict.fromkeys(
                        u for u in r["variants"][2 * j : 2 * j + 2] if str(u) in files
                    )
                )
                for j, cls in enumerate(classes.values())
            }
            variants = {k: v for k, v in variants.items() if v}
            cls = next(
                (
                    c
                    for c in classes.values()
                    if c in key.split("_") or ALIASES.get(c, c) in key.split("_")
                ),
                "",
            )
            add(
                kind,
                key,
                id,
                us,
                "Item_" + key,
                cls,
                "unresolved-frame" if r.get("unknown") else "no-reference",
                variants=variants,
                slot=ty,
                affixes=r["affixes"],
            )
        if g == 29 and id not in tree_ids and us:
            cls = next((c for c in classes.values() if key.startswith(c + "_")), "")
            add(
                "expertise"
                if key.startswith("Barbarian_WeaponExpertise_")
                else "power",
                key,
                id,
                us,
                "Power_" + key,
                cls,
            )
        if g == 111:
            add("glyph", key, id, us, "ParagonGlyph_" + key)
        if g == 106 and key != "Generic_Socket":
            add("paragon", key, id, us, "ParagonNode_" + key)
    for i, v in files.items():
        if int(i) not in used:
            add(
                "art." + tex[str(v[0])]["category"],
                tex[str(v[0])]["key"],
                int(i),
                [int(i)],
            )
    for i, v in tex.items():
        if v.get("file"):
            data.append(
                {
                    "kind": "atlas." + v["category"],
                    "key": v["key"],
                    "id": int(i),
                    "frames": [],
                    "file": v["file"],
                    "hero": "",
                }
            )
    for k in sorted({x["kind"] for x in data}):
        a = [x for x in data if x["kind"] == k]
        stats[k] = {
            "records": len(a),
            "withImage": sum("reason" not in x for x in a),
            "distinctFrames": len({u for x in a for u in x["frames"]}),
        }
    panel = json.loads((base.parent.parent / "data/panel-index.json").read_text())
    legacy = [k for k in panel if re.fullmatch(r"\w+-\d+", k)]
    raw = read("read_errors.json")
    board = read("boards.json")
    nodeids = {c for b in board.values() for c in b["cells"] if c}
    report = {
        "schema": 1,
        "build": build,
        "season": CURRENT_SEASON,
        "seasonName": loc("Season_Season " + str(CURRENT_SEASON))["SeasonName"],
        "classes": classes,
        "trees": tree_totals,
        "boards": len(board),
        "boardRefs": len(nodeids),
        "boardWithoutFrame": [
            rows[str(c)]["key"] for c in nodeids if not rows[str(c)]["frames"]
        ],
        "categories": stats,
        "frames": len(files),
        "textures": len(tex),
        "errors": Counter(raw.values()),
        "unidentified": sum(not rows[i]["key"].strip() for i in raw),
        "imageErrors": read("image_errors.json"),
        "languages": read("languages.json"),
        "languageErrors": read("language_errors.json"),
        "panelNumeric": len(legacy),
        "panelMissing": [k for k in legacy if k.split("-")[1] not in files],
        "missing": Counter(x["reason"] for x in missing),
    }
    write("catalog.json", data)
    write("missing.json", missing)
    write("report.json", report)
    affix_ids = {a for r in rows.values() for a in r.get("affixes", [])}
    write(
        "affixes.json",
        {
            i: {"key": n, "locale": stringids.get(("Affix_" + n).lower())}
            for i, n in affixes.items()
            if i in affix_ids
        },
    )
    print("catalog", len(data), "missing", report["missing"])


if __name__ == "__main__":
    if "--audit-only" not in sys.argv:
        layouts({str(i): {"group": g} for g, i, n in t if g == 106})
        scan()
        images()
        languages()
    audit()
