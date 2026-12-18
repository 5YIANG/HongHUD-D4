import struct
import sys
import zlib
from functools import lru_cache
from pathlib import Path

from PIL import Image

d = Path(sys.argv[1] if len(sys.argv) > 1 else "E:/Games/Diablo IV").resolve()
dest = Path(__file__).resolve().parent / "client.json"
if dest.resolve().is_relative_to(d) or dest.is_symlink():
    raise ValueError("Unsafe output directory")
key = next(
    l.split("|")[2]
    for l in (d / ".build.info").read_text().splitlines()
    if l.split("|")[1] == "1"
)
cfg = dict(
    l.split(" = ", 1)
    for l in (d / "Data/config" / key[:2] / key[2:4] / key).read_text().splitlines()
    if " = " in l
)
idx = {}
B = lambda b: int.from_bytes(b, "big")
L = lambda b: int.from_bytes(b, "little")
for f in sorted((d / "Data/data").glob("*.idx")):
    a = f.read_bytes()
    for i in range(40, 40 + L(a[32:36]), 18):
        idx[a[i : i + 9]] = a[i + 9 : i + 18]


def get(k):
    # Local BLTE chunks only. No downloads or changes to the storage.
    if type(k) == str:
        k = bytes.fromhex(cfg[k].split()[1])[:9]
    x = idx[k]
    n, o = divmod(B(x[:5]), 1 << 30)
    with (d / f"Data/data/data.{n:03}").open("rb") as fp:
        fp.seek(o + 30)
        b = fp.read(L(x[5:]) - 30)
    if b[:4] != b"BLTE":
        raise ValueError("Unsupported archive")

    def dec(a):
        if a[0] == 78:
            return a[1:]
        if a[0] == 90:
            return zlib.decompress(a[1:])
        raise ValueError(a[:12])

    p = B(b[4:8])
    if not p:
        return dec(b[8:])
    out = []
    for i in range(12, p, 24):
        q = p + B(b[i : i + 4])
        out.append(dec(b[p:q]))
        p = q
    return b"".join(out)


def files(k):
    # TVFS prefix tree: map virtual names to local 9-byte encoding keys.
    a = get(k)
    start, size, v, _vs, c, cs = struct.unpack_from(">6I", a, 12)
    w = (cs.bit_length() + 7) // 8

    def walk(i, end, path):
        while i < end:
            p = path
            while a[i] != 255:
                n = a[i]
                i += 1
                p += a[i : i + n] if n else b"/"
                i += n
            j = B(a[i + 1 : i + 5])
            i += 5
            if j >> 31:
                q = i + (j & 0x7FFFFFFF) - 4
                yield from walk(i, q, p)
                i = q
            else:
                off = v + j + 9
                z = c + B(a[off : off + w])
                yield p.decode(), a[z : z + 9]

    return dict(walk(start, start + size, b""))


def catalog(a):
    n = L(a[4:8])
    h = 12 + n * 16
    for g in range(n):
        m = L(a[8 + 4 * g : 12 + 4 * g])
        j = h + L(a[8 + 4 * (g + n) : 12 + 4 * (g + n)])
        for i in range(j, j + m * 12, 12):
            group, id, off = struct.unpack_from("<III", a, i)
            s = j + m * 12 + off
            yield group, id, a[s : a.index(0, s)].decode("utf8", "replace")


f = files(files("vfs-root")["base"])
t = list(catalog(get(f["CoreTOC.dat"])))


def records(a, pad=8):
    # Each grouped SNO record starts on an eight-byte boundary.
    n = L(a[4:8])
    j = 8 + n * 8
    for i in range(8, j, 8):
        id, size = struct.unpack_from("<II", a, i)
        j += pad
        yield id, a[j : j + size]
        j += (size + 7) & ~7


textures = dict(records(get(f["Texture-Base-Global.dat"])))
strings = dict(records(get(f["StringList-Text-zhCN.dat"]), 0))
byname = {(g, name): i for g, i, name in t}


def namebuf(name):
    return strings.get(byname.get((42, name)), b"")


def meta(i):
    return get(f["meta/" + str(i)])


def loc(name):
    return translate(namebuf(name))


def translate(b):

    def string(j):
        off, size = struct.unpack_from("<II", b, j)
        return b[off : off + size].rstrip(b"\0").decode()

    return {string(j + 8): string(j + 24) for j in range(32, 32 + L(b[20:24]), 40)}


def frames():
    for id, b in textures.items():
        pos, size = struct.unpack_from("<II", b, 88)
        for j in range(pos, pos + size, 36):
            yield L(b[j : j + 4]), (id, j)


icons = dict(frames())


@lru_cache(3)
def atlas(id):
    b = textures[id]
    w, h = struct.unpack_from("<HH", b, 20)
    fmt = L(b[12:16])
    p = get(f["payload/" + str(id)])
    if fmt == 0:
        return Image.frombytes("RGBA", (w, h), p, "raw", "BGRA", L(b[124:128]) // h, 1)
    pitch = L(b[124:128]) * (2 if fmt in (46, 47) else 1) // h
    return Image.frombytes(
        "RGBA", (pitch, h), p, "bcn", ({46: 1, 47: 1, 48: 2, 49: 3, 50: 7}[fmt],)
    ).crop((0, 0, w, h))


def crop(u):
    id, j = icons[u]
    im = atlas(id)
    return im.crop(
        tuple(
            round(n * r)
            for n, r in zip(im.size * 2, struct.unpack_from("<4f", textures[id], j + 4))
        )
    )
