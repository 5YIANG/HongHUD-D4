"""Read current tree decorations independently of Power icons."""

import struct
from collections import Counter
from client_archive import crop, byname, cfg, icons, loc, meta, t
from library import namehash, read, write, safe, root

if cfg["build-name"] != "74542_Win64Client_3_3_1":
    raise ValueError("Check SNO offsets for this client")


def u(b, p):
    return struct.unpack_from("<I", b, p)[0]


heroes = [name for g, i, name in t if g == 74 and name != "Axe Bad Data"]
tags = meta(byname[20, "SkillTags"])
labels = loc("SkillTags")
lookup = {}
tag_names = {}
for pos in range(16 + u(tags, 96), len(tags), 352):
    key = tags[pos : pos + 256].split(b"\0")[0].decode()
    tag_names[namehash(key.lower())] = key
    if key.startswith("Skill_Primary_"):
        lookup[namehash(key.lower())] = (pos, key)

# Resolve the named controls and follow their property blocks. The SkillNode
# image and its Unavailable/Available/Claimed decorations are distinct.
ui = meta(byname[46, "SkillTree"])
form_templates = {"Wolf": "Werewolf", "Bear": "Werebear", "Human": "Human"}
form_counts = Counter()
branch_powers = {}
extra_frames = {}


def inspect_branch(power, ident, data, node):
    # Check aligned atlas IDs independently of the normal four-field lookup.
    def refs(blob):
        return {x for x, in struct.iter_unpack("<I", blob[:len(blob) // 4 * 4])
                if x > 65535 and x in icons}

    if refs(data[node:node + 88]) != {u(data, node + 76)}:
        raise ValueError(("unexpected node art", ident))
    if ident in branch_powers:
        return
    base = set(struct.unpack_from("<4I", power, 2880))
    if len(base) != 4 or not base.issubset(icons) or 0 in base:
        raise ValueError(ident)
    branch_powers[ident] = base
    known = base.copy()
    start = 16 + u(power, 3032)
    for pos in range(start, start + u(power, 3036), 96):
        known.update(struct.unpack_from("<4I", power, pos + 76))
    extra = refs(power) - known
    if extra:
        # The +2976 array is the same 592-byte effect table used in formula_data.
        start = 16 + u(power, 2976)
        effects = {u(power, j + 196) for j in range(start, start + u(power, 2980), 592)}
        if not extra.issubset(effects):
            raise ValueError((ident, extra))
        extra_frames[ident] = sorted(extra)


def template_layers(name):
    start = ui.index(("Template_" + name).encode() + bytes(1))
    result = {}
    for field in range(start, start + 1800, 4):
        length = u(ui, field + 4)
        if not 2 <= length <= 32:
            continue
        off = 16 + u(ui, field)
        key = ui[off:off + length - 1]
        if key not in (b"Unavailable", b"Available", b"Claimed", b"StaticAvailable_Blink", b"SkillNode"):
            continue
        control = 16 + u(ui, field + 16)
        block = 16 + u(ui, control + 80)
        size = u(ui, control + 84)
        if not size or block < start or block + size > len(ui):
            raise ValueError((name, key))
        ids = [u(ui, j) for j in range(block, block + size, 4)
               if u(ui, j) > 65535 and u(ui, j) in icons]
        result[key.decode()] = ids
    return result


layers = {key: template_layers("FormNode_" + name) for key, name in form_templates.items()}
for key, layer in layers.items():
    print(key, layer)
    for state in ("Unavailable", "Available", "Claimed", "StaticAvailable_Blink"):
        frame, = layer[state]
        if icons[frame][0] != 2417911 or not crop(frame).getbbox():
            raise ValueError((key, state))
for template in ("RankNode", "SkillNodeModify"):
    print(template, template_layers(template))


def tag_list(blob, offset):
    pos = 16 + u(blob, offset)
    size = u(blob, offset + 4)
    if size % 8 or (size and pos + size > len(blob)):
        raise ValueError((pos, size))
    return {tag_names.get(u(blob, j), "") for j in range(pos, pos + size, 8)}


def form_info(power, q, variants, border):
    added = tag_list(power, q + 48)
    forms = [t.split("_")[-1] for t in added if t.startswith("Druid_Shapeshift_Tooltip_")]
    if border:
        if forms:
            raise ValueError(forms)
        return {}
    form, = forms
    base = tag_list(power, 120)
    if form == "Versatile":
        if any(variants) or "Skill_Versatile" not in base:
            raise ValueError((variants, base))
    else:
        if variants != (3271654496,) * 4:
            raise ValueError(variants)
        enum = u(power, q + 92)
        if enum == 0xFFFFFFFF:
            if "Druid_Skill_Default_Shapeshift_" + form not in base:
                raise ValueError((form, base))
        elif {1: "Bear", 2: "Wolf"}[enum] != form or "Skill_" + form not in added:
            raise ValueError((enum, form))
    form_counts[form] += 1
    return dict(formTag=form)


rewards = read("rewards.json")
mods = read("planner.json")["mods"]
frames = read("frames.json")
tree_art = {}
war = {}
merc = {}
inline = {}
for token in (
    "Marker_PriorityQuestProgress_Unlock",
    "bullet",
    "arrow",
    "AttributeBullet_GreaterAffix",
):
    frame = namehash(token)
    crop(frame).save(safe(root / f"inline/{frame}.webp"), lossless=True)
    inline[token] = frame
powers = {i: n for g, i, n in t if g == 29}
stats = Counter()
transparent = Counter()
for sno, tree in read("trees.json").items():
    name = tree["key"]
    if name.startswith("Warplans_"):
        record = byname[170, name]
        b = meta(record)
        tab, bg = u(b, 72), u(b, 80)
        if not all(str(x) in frames for x in (tab, bg)):
            raise ValueError(name)
        war[name] = dict(
            sno=record,
            tab=tab,
            background=bg,
            label=loc("GenericSkillTree_" + name)["Name"],
        )
        continue
    if name.startswith("Mercenary_"):
        ident = byname[141, name.replace("Mercenary_", "MercenaryClass_")]
        record = meta(ident)
        power = u(record, 40)
        if u(record, 36) != int(sno):
            raise ValueError(name)
        icon = u(meta(power), 2880)
        merc[name] = dict(
            power=power, frame=icon, label=loc("Power_" + powers[power])["name"]
        )
        continue
    hero = heroes.index(name.removesuffix("_NEW"))
    data = meta(int(sno))
    nodes = tree["nodes"]
    deco = {}
    categories = {}
    for index, n in enumerate(nodes):
        p = 16 + u(data, 64) + 88 * index
        if u(data, p) != n["id"]:
            raise ValueError(name)
        if not n["reward"]:
            continue
        v = rewards[str(n["reward"])]
        power = meta(v["power"])
        if v["kind"] == 0:
            offset, tag = lookup[u(power, 100)]
            frame = u(tags, offset + 288 + 4 * hero)
            if frame:
                categories[index] = (tag, frame)
            continue
        start = 16 + u(power, 3032)
        number, expected = mods[f"{v['power']}-{v['modifier']}"]
        q = next(
            j
            for j in range(start, start + u(power, 3036), 96)
            if u(power, j) == v["modifier"] and u(power, j + 8) == number
        )
        variants = struct.unpack_from("<4I", power, q + 76)
        if variants[0] != expected:
            raise ValueError(v)
        if variants[0]:
            transparent[variants[0]] += 1
        border = u(data, p + 76)
        if border and icons[border][0] != 2474880:
            raise ValueError(border)
        if not variants[0] and any(variants):
            raise ValueError(v)
        deco[n["id"]] = dict(border=border, variants=variants)
        if not variants[0] and border:
            inspect_branch(power, v["power"], data, p)
        if variants[0] in (0, 3271654496):
            deco[n["id"]].update(form_info(power, q, variants, border))
        stats[bool(variants[0]), bool(border)] += 1
    hubs = {}
    for i, n in enumerate(nodes):
        if n["reward"]:
            continue
        nearby = [
            categories[a + b - i]
            for a, b in tree["edges"]
            if i in (a, b) and a + b - i in categories
        ]
        if len(nearby) < 2:
            continue
        if len(set(nearby)) != 1:
            raise ValueError(nearby)
        tag, frame = nearby[0]
        hubs[n["id"]] = dict(tag=tag, frame=frame, label=labels[tag + "_TagName"])
    print(name, [(x["label"], x["frame"]) for x in hubs.values()])
    if len(hubs) != 6:
        raise ValueError(name)
    tree_art[name] = dict(hubs=hubs, mods=deco)
print(stats, form_counts)
print("Branch powers, other effect frames:", len(branch_powers), extra_frames)
if form_counts != {"Wolf": 13, "Bear": 14, "Human": 10, "Versatile": 6}:
    raise ValueError(form_counts)
# A valid image reference does not imply a visible center.
blank = {frame: count for frame, count in transparent.items() if not crop(frame).getbbox()}
print("Transparent modifier frames:", blank)
if blank != {3271654496: 37}:
    raise ValueError(blank)
if len(war) != 9 or len(tree_art) != 8 or sum(stats.values()) != 1402:
    raise ValueError(stats)
rarities = {}
for item in read("catalog.json"):
    if item["kind"] not in ("equipment", "charm", "seal"):
        continue
    b = meta(item["id"])
    rarities[item["key"]] = u(b, 32)
write(
    "planner-art.json",
    dict(formLayers=layers, rarities=rarities, war=war, trees=tree_art, merc=merc, inline=inline),
)
