"""Convert an authorized local S16 map export to a private, user-supplied atlas.

Python 3.10+, Pillow and NumPy. No network access or game files are used.
The input directory holds the map-display JSON and seven matching WebPs.
"""
import argparse
import hashlib
import json
from pathlib import Path

import numpy as np
from PIL import Image

DISPLAY = 'map-display.c37296e3.json'
CHECKSUMS = {
    DISPLAY: 'c37296e3609ebe4a82ce1dda3a1a415dae52dd8a6ecbd630e79136e1f389eab3',
    'fractured-peaks.webp': '8e299dea847323c6b85c119034a4f564326705a3cef74598fc6e9d8cdfa3cc75',
    'hawezar.webp': 'dc20ca35e32e4bd377eef3ef437220f183cfc0584efa1a95a0c395790637720a',
    'scosglen.webp': 'aa47883f9715062fee22464dc95db3b0e05c85615ea5cea52c162e047f1624a8',
    'dry-steppes.webp': '62bbfd15e09b403deed654eb2c7ef544081ba3272ca1293d93882212bd3a5495',
    'kehjistan.webp': 'a5d5c17a89a9027b8dc9bab6ad761deaf9dba927846f3635e7f22bfe0e5f4434',
    'nahantu.webp': '3fd2b1f9294ae9e1404c2c87895b5501bada1d6f596a0b12feecdb302d4c57bd',
    'skovos.webp': '3bda4d6d601a6a56c5112fbdb4de744b2faf508b8bf1574cc50c239647e0c9cb',
}


def waypoints(r, g, b):
    # Observed cyan glyph centres only. Moving icons can cover the terrain on
    # either view, so a glyph by itself cannot confirm a location.
    y, x = np.where((b-r > 42) & (g-r > 34) & (b > 158) & (g > 146))
    result = []
    while len(y):
        member = (abs(x - x[0]) < 30) & (abs(y - y[0]) < 43)
        if member.sum() >= 80:
            result.append([round(float(x[member].mean())), round(float(y[member].mean()))])
        y, x = y[~member], x[~member]
    return result


def prepare(cache, out):
    for name, digest in CHECKSUMS.items():
        path = cache / name
        if hashlib.sha256(path.read_bytes()).hexdigest() != digest:
            raise ValueError('unexpected source revision: ' + name)

    source = json.loads((cache / DISPLAY).read_bytes())
    rows, terrain = [], bytearray()
    for area in source['maps']:
        # Leaflet CRS.Simple uses a bottom-left origin; the capture is top-left.
        slug = area['id']
        w, h = area['width'], area['height']
        points = [(p['x'], h - p['y']) for p in source['points']
                  if p['type'] == 'hellwyrm' and p['map_id'] == slug]
        if not points:
            continue
        assert len(set(points)) == len(points)
        assert all(0 <= x < w and 0 <= y < h for x, y in points)
        with Image.open(cache / (slug + '.webp')) as im:
            assert im.size == (w, h)
            r, g, b = np.asarray(im.convert('RGB'), dtype=np.int16).transpose(2, 0, 1)
        # Keep only the monochrome terrain classification near candidate points.
        # Neither source artwork nor any of the original icons are packaged.
        left, top = np.maximum(0, np.min(points, axis=0) - 104).tolist()
        right, bottom = np.minimum([w, h], np.max(points, axis=0) + 105).tolist()
        # The desaturated coast on the Kehjistan atlas loses entire branches
        # to a red-only mask. Separate its brown contours by luminance as well.
        if slug == "kehjistan":
            edge = (r - g >= 26) & (g < 74) & (r - b >= 34)
        else:
            edge = (r - g >= 38) & (g < 85) & (r - b >= 44)
        # Ignore one-pixel speckle and the texture's horizontal hatching.
        votes = sum(np.roll(edge.astype(np.uint8), (dy, dx), (0, 1))
                    for dx in (-1, 0, 1) for dy in (-1, 0, 1))
        mask = votes[top:bottom, left:right] >= 5
        terrain.extend(np.packbits(mask, bitorder='little').tobytes())
        rows.append(dict(id=slug, name=area['name_zh'], origin=[left, top],
                         size=[right - left, bottom - top], points=points,
                         waypoints=[(x, y) for x, y in waypoints(r, g, b)
                                    if left <= x < right and top <= y < bottom]))
    assert len(rows) == 7 and sum(len(row['points']) for row in rows) == 269
    out.mkdir(exist_ok=False, parents=True)
    (out / 'terrain.bin').write_bytes(terrain)
    text = '[\n' + ',\n'.join('  ' + json.dumps(row, ensure_ascii=False) for row in rows) + '\n]\n'
    (out / 'zones.json').write_text(text, encoding='utf-8', newline='\n')
    print('S16', source['version'], [(z['id'], len(z['points'])) for z in rows], len(terrain))


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('cache', type=Path)
    parser.add_argument('output', type=Path, help='new atlas directory')
    args = parser.parse_args()
    prepare(args.cache, args.output)
