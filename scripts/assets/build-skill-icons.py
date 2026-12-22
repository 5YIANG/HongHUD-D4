"""Verify or refresh skill category templates from the installed client."""
import argparse
import io
import json
import sys
from pathlib import Path

from PIL import Image

ROOT = Path(__file__).resolve().parents[2]
BUILD = "3.3.1.74542"
HUBS = ("basic", "core", "defensive", "brawling", "weapon_mastery", "ultimate")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--client", type=Path, required=True)
    parser.add_argument("--write", action="store_true")
    args = parser.parse_args()
    rows = (args.client / ".build.info").read_text().splitlines()
    fields = [name.split("!")[0] for name in rows[0].split("|")]
    active = next(row.split("|") for row in rows[1:] if row.split("|")[1] == "1")
    if active[fields.index("Version")] != BUILD:
        raise ValueError(f"Recheck skill category frames against client {BUILD}")

    sys.path.insert(0, str(ROOT / "experiments/build-planner"))
    sys.argv = [sys.argv[0], str(args.client)]
    import client_archive as archive

    atlas = archive.byname[44, "2DUI_SkillCategoryIcon"]
    catalog = json.loads((ROOT / "src/shared/catalog.json").read_bytes())["icons"]
    outputs = {}
    for frame in sorted({i for group in catalog.values() for i in group}):
        if archive.icons[frame][0] != atlas:
            raise ValueError(f"Unexpected atlas for frame {frame}")
        image = archive.crop(frame)
        if not image.getbbox():
            raise ValueError(f"Empty frame {frame}")
        outputs[str(frame)] = image
    # Legacy plans without hub IDs use the Barbarian templates in matcher order.
    for name, frame in zip(HUBS, catalog["Barbarian"], strict=True):
        outputs[f"hub_{name}"] = outputs[str(frame)]

    encoded = {}
    for name, image in outputs.items():
        path = ROOT / "data/assets" / f"{name}.webp"
        if args.write:
            buffer = io.BytesIO()
            image.save(buffer, "WEBP", lossless=True, exact=True, method=6)
            encoded[path] = buffer.getvalue()
        with Image.open(io.BytesIO(encoded[path]) if args.write else path) as saved:
            if (saved.format != "WEBP" or saved.size != image.size
                    or saved.convert("RGBA").tobytes() != image.tobytes()):
                raise ValueError(f"Template differs from client: {path.name}")
    for path, data in encoded.items():
        path.write_bytes(data)
    print(f"{BUILD}: verified {len(outputs)} templates from Texture {atlas}")


if __name__ == "__main__":
    main()
