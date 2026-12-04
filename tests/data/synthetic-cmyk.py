"""Generates `synthetic-cmyk.icc`, a small CMYK output profile for tests.

The profile models a made-up press whose inks are slightly contaminated, so
conversions through it differ visibly from Typst's naive RGB/CMYK formulas.
It contains coarse lut16 tables for both directions (A2B and B2A) and is not
suitable for real print work.

Run with `python3 tests/data/synthetic-cmyk.py`.
"""

import pathlib
import struct

A2B_GRID = 6
B2A_GRID = 9
D50 = (0.9642, 1.0, 0.8249)


def press(c, m, y, k):
    """Linear-light RGB reflectance of the simulated press for CMYK ink."""
    r = (1 - c) * (1 - 0.15 * m) * (1 - 0.05 * y)
    g = (1 - 0.2 * c) * (1 - m) * (1 - 0.1 * y)
    b = (1 - 0.05 * c) * (1 - 0.25 * m) * (1 - y)
    black = 1 - 0.97 * k
    return tuple(0.03 + 0.97 * v * black for v in (r, g, b))


def rgb_to_lab(rgb):
    r, g, b = rgb
    x = 0.4360747 * r + 0.3850649 * g + 0.1430804 * b
    y = 0.2225045 * r + 0.7168786 * g + 0.0606169 * b
    z = 0.0139322 * r + 0.0971045 * g + 0.7141733 * b

    def f(t):
        return t ** (1 / 3) if t > 216 / 24389 else (24389 / 27 * t + 16) / 116

    fx, fy, fz = (f(v / w) for v, w in zip((x, y, z), D50))
    return 116 * fy - 16, 500 * (fx - fy), 200 * (fy - fz)


def lab_to_rgb(lab):
    l, a, b = lab
    fy = (l + 16) / 116
    fx = fy + a / 500
    fz = fy - b / 200

    def finv(t):
        return t**3 if t**3 > 216 / 24389 else (116 * t - 16) / (24389 / 27)

    x, y, z = (finv(t) * w for t, w in zip((fx, fy, fz), D50))
    r = 3.1338561 * x - 1.6168667 * y - 0.4906146 * z
    g = -0.9787684 * x + 1.9161415 * y + 0.0334540 * z
    b = 0.0719453 * x - 0.2289914 * y + 1.4052427 * z
    return tuple(min(max(v, 0.0), 1.0) for v in (r, g, b))


def separate(target):
    """Finds CMYK ink amounts that reproduce a linear RGB reflectance."""
    k = max(0.0, 0.9 * (1 - max(target)) - 0.1)
    cmy = [0.0, 0.0, 0.0]
    for _ in range(200):
        actual = press(*cmy, k)
        for i in range(3):
            cmy[i] = min(max(cmy[i] + 1.5 * (actual[i] - target[i]), 0.0), 1.0)
    return (*cmy, k)


def encode_lab(lab):
    l, a, b = lab
    clamp = lambda v: min(max(round(v), 0), 65535)
    return clamp(l / 100 * 65280), clamp((a + 128) * 256), clamp((b + 128) * 256)


def lut16(inputs, outputs, grid, clut):
    data = b"mft2" + bytes(4) + struct.pack(">BBBB", inputs, outputs, grid, 0)
    data += b"".join(struct.pack(">i", v) for v in (65536, 0, 0, 0, 65536, 0, 0, 0, 65536))
    data += struct.pack(">HH", 2, 2)
    data += struct.pack(">HH", 0, 65535) * inputs
    data += b"".join(struct.pack(">H", v) for v in clut)
    data += struct.pack(">HH", 0, 65535) * outputs
    return data


def nodes(grid, dims):
    if dims == 0:
        yield ()
        return
    for i in range(grid):
        for rest in nodes(grid, dims - 1):
            yield (i / (grid - 1), *rest)


def a2b():
    clut = []
    for cmyk in nodes(A2B_GRID, 4):
        clut.extend(encode_lab(rgb_to_lab(press(*cmyk))))
    return lut16(4, 3, A2B_GRID, clut)


def b2a():
    clut = []
    for l, a, b in nodes(B2A_GRID, 3):
        lab = (l * 65535 / 65280 * 100, a * 65535 / 256 - 128, b * 65535 / 256 - 128)
        clut.extend(round(v * 65535) for v in separate(lab_to_rgb(lab)))
    return lut16(3, 4, B2A_GRID, clut)


def text_description(text):
    ascii = text.encode() + b"\0"
    return b"desc" + bytes(4) + struct.pack(">I", len(ascii)) + ascii + bytes(4 + 4 + 2 + 1 + 67)


def s15(v):
    return struct.pack(">i", round(v * 65536))


def profile():
    tables = {
        b"desc": text_description("Typst synthetic CMYK test profile"),
        b"cprt": b"text" + bytes(4) + b"No copyright, use freely\0",
        b"wtpt": b"XYZ " + bytes(4) + b"".join(s15(v) for v in D50),
        b"A2B0": a2b(),
        b"B2A0": b2a(),
    }
    aliases = {b"A2B1": b"A2B0", b"A2B2": b"A2B0", b"B2A1": b"B2A0", b"B2A2": b"B2A0"}
    tags = list(tables) + list(aliases)

    offset = 128 + 4 + 12 * len(tags)
    placed, body = {}, b""
    for sig, data in tables.items():
        placed[sig] = (offset + len(body), len(data))
        body += data + bytes(-len(data) % 4)
    for alias, target in aliases.items():
        placed[alias] = placed[target]

    table = struct.pack(">I", len(tags))
    table += b"".join(sig + struct.pack(">II", *placed[sig]) for sig in tags)
    size = 128 + len(table) + len(body)

    header = struct.pack(">I", size) + bytes(4) + bytes([2, 0x10, 0, 0])
    header += b"prtr" + b"CMYK" + b"Lab "
    header += struct.pack(">6H", 2026, 1, 1, 0, 0, 0) + b"acsp" + bytes(4)
    header += bytes(4 + 4 + 4 + 8) + struct.pack(">I", 0)
    header += b"".join(s15(v) for v in D50) + bytes(4)
    header += bytes(128 - len(header))
    return header + table + body


path = pathlib.Path(__file__).with_suffix(".icc")
path.write_bytes(profile())
print(f"wrote {path} ({path.stat().st_size} bytes)")
