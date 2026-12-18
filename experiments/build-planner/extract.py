import base64
import html
import io
import json
import re

from client_archive import L, atlas, byname, cfg, crop, dest, icons, loc, meta, t
from PIL import Image

out = {
    "images": {},
    "items": {},
    "skills": {},
    "effects": {},
    "terms": {},
    "sources": {},
    "build": cfg["build-name"],
}


def save(k, im, source):
    stream = io.BytesIO()
    im.save(stream, format="WEBP", lossless=True)
    out["images"][k] = (
        "data:image/webp;base64," + base64.b64encode(stream.getvalue()).decode()
    )
    out["sources"][k] = source


def saveicon(k, u, sno):
    if not u or u not in icons:
        raise ValueError((k, u))
    save(k, crop(u), {"sno": sno, "frame": u, "texture": icons[u][0]})


def clean(s):
    # Keep unresolved runtime values visibly distinct from fixed game text.
    s = re.sub(r"\{if:[^}]+\}.*?\{/if\}", "", s, flags=re.DOTALL)
    s = re.sub(r"\[[^\]]+\]", lambda m: "◇%" if "%" in m[0] else "◇", s)
    s = re.sub(r"\{icon:[^}]+\}", "◆ ", s)
    s = re.sub(r"\{(?:/?c(?:_[^}]*)?|/?[bu]|/?i|/?s|/?color[^}]*)\}", "", s)
    s = re.sub(r"\{[^}]+\}", "◇", s)
    return html.escape(s.strip()).replace("\r", "").replace("\n", "<br>")


refs = {i: (g, n) for g, i, n in t}


def item(k, n, barb=False):
    i = byname[73, n]
    b = meta(i)
    u = L(b[440:444])
    if not u:
        u = next(
            (
                L(b[j : j + 4])
                for j in ([384, 388] if barb else [376, 380]) + list(range(376, 440, 4))
                if L(b[j : j + 4]) in icons and L(b[j : j + 4]) > 5000
            ),
            0,
        )
    if not u:
        u = L(meta(L(b[24:28]))[3360:3364])
    saveicon(k, u, i)
    info = loc("Item_" + n)
    # Resolve powers linked by the item, including expansion-specific variants.
    powers = [
        refs[x][1]
        for j in range(632, len(b), 4)
        if (x := L(b[j : j + 4])) in refs and refs[x][0] == 104
    ]
    desc = next(
        (
            loc("Affix_" + s)["Desc"]
            for s in powers + [n]
            if s.startswith(n) and "Desc" in loc("Affix_" + s)
        ),
        info.get("RuneDescription", ""),
    )
    out["items"][k] = {
        "name": clean(info["Name"]),
        "desc": clean(desc),
        "flavor": clean(info.get("Flavor", "")),
        "record": n,
    }


for k in [
    "Helm_Generic_003",
    "Helm_Barb_100",
    "Chest_Sorc_002",
    "Gloves_Barb_001",
    "Boots_Sorc_100",
    "Pants_Generic_102",
    "Ring_Sorc_100",
    "Ring_Barb_100",
    "1HFocus_Sorc_100",
    "1HMace_Sorc_100",
    "1HSword_Barb_101",
    "2HSword_Generic_001",
    "Amulet_Sorc_101",
    "Amulet_Barb_100",
    "Chest_Barb_101",
]:
    item(k, k.replace("_", "_Unique_", 1), "Barb" in k)
for k, n in {
    "Gloves": "Gloves",
    "Boots": "Boots",
    "Helm": "Helm",
    "ChestArmor": "Chest",
    "Ring": "Ring",
    "Mace2H": "2HMace",
    "Sword": "1HSword",
    "PushRing": "Ring",
}.items():
    item(k, n + "_Rare_Generic_00" + ("3" if k == "Ring" else "2"))
for j, n in enumerate(
    [
        "Condition_Bomb",
        "Effect_Sorcerer_Teleport",
        "Condition_OnCastCoreSkill",
        "Effect_CritBuff",
        "Condition_OnMove",
    ]
):
    item("rune" + str(j), "Rune_" + n)
for h, n in enumerate(["Sorc_04", "Barb_01"]):
    out["effects"][h] = [
        clean(
            loc("Affix_Talisman_SetPower_" + n.replace("_", "") + "_0" + str(j))["Desc"]
        )
        for j in (1, 2, 3)
    ]
    for j in range(1, 6):
        item(f"charm{h}{j}", "Talisman_Charm_Set_" + n + "_0" + str(j))
for j, n in enumerate(
    [
        "Ring_Unique_Generic_108",
        "2HMace_Unique_Generic_001",
        "1HSword_Unique_Barb_101",
        "2HSword_Unique_Generic_001",
    ]
):
    item("spare" + str(j), "Talisman_Charm_Unique_" + n)
item("gem7", "Talisman_Seal_MythicUnique_03")
for i in [
    167341,
    297039,
    292074,
    288106,
    514030,
    517417,
    206435,
    211871,
    184600,
    375484,
    210919,
    211938,
    206504,
    1580746,
    687667,
    687651,
    687646,
    byname[29, "Warplans_General_Activity_Helltide"],
]:
    n = refs[i][1]
    info = loc("Power_" + n)
    name = info["name"]
    saveicon(name, L(meta(i)[2880:2884]), i)
    extra = (
        loc("Power_" + n.replace("Sorcerer_", "Sorcerer_Enchantment_")).get("desc", "")
        if n.startswith("Sorcerer_")
        else ""
    )
    if i in [687667, 687651, 687646]:
        out.setdefault("expertise", []).append(name)
    out["skills"][name] = {
        "desc": [clean(info["desc"])],
        "extra": clean(extra),
        "tags": [],
    }
for k in ["Berserk", "Barrier", "Immune", "Incapacitated", "Unstoppable", "Overpower"]:
    v = loc("SkillTags")
    out["terms"][v["Keyword_" + k + "_TagName"]] = clean(
        v["Keyword_" + k + "_Description"]
    )
out["glyphs"] = {}
for code in ["014", "019"]:
    n = "Rare_" + code + "_Dexterity_Side"
    i = byname[111, n]
    name = loc("ParagonGlyph_" + n)["Name"]
    out["glyphs"][name] = clean(loc("Power_ParagonGlyph_" + code)["desc"])
    saveicon(name, L(meta(i)[28:32]), i)
for k, id, box in [
    ("hero0", 1912481, None),
    ("hero1", 2156980, None),
    ("relic", 2441457, (0, 0, 1440, 1336)),
    ("slot", 2326232, (1, 1, 321, 393)),
    ("paper", 602265, (1, 157, 558, 708)),
    ("Sorcerer", 1390301, (1, 405, 201, 605)),
    ("Barbarian", 1390301, (1, 1, 201, 201)),
]:
    im = atlas(id).copy()
    if box:
        im = im.crop(box)
    if k in ["Sorcerer", "Barbarian", "slot"]:
        im.thumbnail((152, 152))
    if k == "relic":
        im.thumbnail((640, 640))
    save(k, im, id)
for q in ["Mythic", "Set", "Legendary", "Rare"]:
    i = byname[44, "2DUI_TooltipBackgroundRarity_" + q]
    im = atlas(i)
    # Reassemble the three top tiles in the original UI texture.
    top = Image.new("RGBA", (384, 128))
    for col, x in enumerate([131, 1, 261]):
        top.paste(im.crop((x, 261, x + 128, 389)), (128 * col, 0))
    save(q, top, i)
if dest.exists() and dest.stat().st_nlink > 1:
    raise ValueError("Output must not be a hard link")
dest.write_text(json.dumps(out, ensure_ascii=False), encoding="utf8")
print(out["build"], len(out["images"]))
