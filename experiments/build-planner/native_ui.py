"""Read the locale-specific font payloads and verify the current UI bindings."""

import hashlib
import re
import struct

from client_archive import L, byname, files, get, icons, loc, meta
from library import namehash, root, safe, write

# The common face names in base refer to different fonts in each locale.
locale = "zhCN"
bundle = files(files("vfs-root")[locale + "_Text"])
faces = {}
for name in (
    "SansSerif",
    "SansSerif_Medium",
    "Serif",
    "ExocetMedium",
    "SansSerif_Italic",
    "SansSerif_MediumItalic",
):
    sno = byname[19, name]
    blob = get(bundle[f"payload/{sno}"])
    if L(blob[:4]) != sno or L(blob[12:16]) != len(blob):
        raise ValueError(name)
    font = blob[32:]
    if font[:4] != b"\x00\x01\x00\x00":
        raise ValueError(name)
    count = int.from_bytes(font[4:6], "big")
    tables = {}
    for tag, _, offset, size in struct.iter_unpack(
        ">4sIII", font[12 : 12 + 16 * count]
    ):
        if offset + size > len(font):
            raise ValueError(tag)
        tables[tag] = font[offset : offset + size]
    names = tables[b"name"]
    _, n, start = struct.unpack_from(">HHH", names)
    family = next(
        names[start + pos : start + pos + length].decode("utf-16-be")
        for platform, _, lang, kind, length, pos in struct.iter_unpack(
            ">6H", names[6 : 6 + 12 * n]
        )
        if platform == 3 and lang == 2052 and kind == 4
    )
    sha = hashlib.sha256(font).hexdigest()
    path = next((x["file"] for x in faces.values() if x["sha256"] == sha), None)
    if not path:
        path = f"fonts/{locale}/{sno}.ttf"
        safe(root / path).write_bytes(font)
    faces[name] = dict(
        sno=sno,
        file=path,
        family=family,
        sha256=sha,
        weight=int.from_bytes(tables[b"OS/2"][4:6], "big"),
    )
    print(name, family, path)
write("fonts/zhCN/index.json", faces)


# Template icons may be inherited rather than repeated on every instance.
def frame_before(panel, label, offset):
    data = meta(byname[46, panel])
    pos = data.index(label.encode() + b"\0") + offset
    return L(data[pos : pos + 4])


bindings = {}


def bind(key, frame, atlas):
    if (29, key) not in byname or icons[frame][0] != atlas:
        raise ValueError((key, frame))
    bindings[key] = dict(frame=frame, atlas=atlas)


for k, label in (
    ("Legion", "Legion"),
    ("Vanguard", "Vanguard"),
    ("Mastermind", "Manipulator"),
    ("Ritualist", "Ritualist"),
):
    frame = frame_before(
        "WarlockMechanic", "WarlockShardOption_" + label, 912 if k != "Legion" else 984
    )
    bind("Warlock_ClassMechanic_" + k, frame, 2365457)

oaths = loc("PaladinOath")
for number, key in enumerate(("Zealot", "Juggernaut", "Judgement", "Angel"), 1):
    # Oath3 inherits the hammer in the base selection button.
    frame = (
        frame_before("PaladinMechanic", "Oath" + str(number), 888)
        if number <= 2
        else (270599908 if number == 3 else 689114888)
    )
    if struct.pack("<I", frame) not in meta(byname[46, "PaladinMechanic"]):
        raise ValueError(key)
    bind("Paladin_Oath_" + key, frame, 2420597)
    bindings["Paladin_Oath_" + key]["label"] = oaths[f"Oath{number}Name"]

# Build 74542: three 328-byte army groups, three 104-byte spec slots each.
# Join the slot's sacrifice power to the exact, case-sensitive LabelIcon token.
army = loc("NecromancerArmy")
hero = meta(byname[74, "Necromancer"])
powers = {v: k for (group, k), v in byname.items() if group == 29}
for index, group in enumerate(("Warrior", "Mage", "Golem")):
    for j in range(3):
        slot = f"{group}Spec{j + 1}"
        power = struct.unpack_from("<I", hero, 248 + 328 * index + 104 * j)[0]
        key = powers[power]
        family = group if index == 2 else "Skeleton" + group
        if not key.startswith("Necromancer_" + family + "_") or not key.endswith(
            "_Passive_Sacrifice"
        ):
            raise ValueError((slot, key))
        label = army[slot + "_Label"]
        match = re.fullmatch(
            r"\{icon:([^,]+),\s*[0-9.]+\}(.+)", army[slot + "_LabelIcon"]
        )
        if not match or match[2] != label or match[1] != "NecroArmy_" + slot + "_Icon":
            raise ValueError(slot)
        bind(key, namehash(match[1]), byname[44, "2DUI_NecromancerArmy_02"])
        bindings[key].update(
            slot=slot,
            power=power,
            icon=match[1],
            label=label,
            order=index * 3 + j,
            unit=army["UnitType_" + group],
        )
if len(set(x["frame"] for x in bindings.values())) != 17:
    raise ValueError("Duplicate frame")
write("mechanic-frames.json", bindings)
print("Verified", len(bindings), "mechanic frames")
