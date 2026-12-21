"""Membuat ikon aplikasi (not balok di kotak biru) tanpa paket tambahan."""
import struct
import zlib
from pathlib import Path


def pixel(x, y):
    """x, y dalam 0..1. Mengembalikan RGBA."""
    r = 0.22
    dx, dy = max(r - x, 0, x - (1 - r)), max(r - y, 0, y - (1 - r))
    if dx * dx + dy * dy > r * r:
        return (0, 0, 0, 0)
    head = any(((x - cx) / 0.12) ** 2 + ((y - cy) / 0.095) ** 2 <= 1
               for cx, cy in ((0.31, 0.72), (0.66, 0.66)))
    stem = (0.37 <= x <= 0.43 and 0.28 <= y <= 0.72) or (0.72 <= x <= 0.78 and 0.22 <= y <= 0.66)
    top = 0.28 - (x - 0.37) * 0.146
    beam = 0.37 <= x <= 0.78 and top <= y <= top + 0.12
    if head or stem or beam:
        return (255, 255, 255, 255)
    t = y
    return (int(30 - 30 * t), int(150 - 60 * t), int(235 - 50 * t), 255)


def png(size, samples=4):
    rows = bytearray()
    for j in range(size):
        rows.append(0)
        for i in range(size):
            total = [0, 0, 0, 0]
            for a in range(samples):
                for b in range(samples):
                    p = pixel((i + (a + .5) / samples) / size, (j + (b + .5) / samples) / size)
                    for k in range(3):
                        total[k] += p[k] * p[3]
                    total[3] += p[3]
            alpha = total[3]
            rows += bytes([total[k] // alpha if alpha else 0 for k in range(3)] + [alpha // samples ** 2])

    def chunk(kind, data):
        return struct.pack(">I", len(data)) + kind + data + struct.pack(">I", zlib.crc32(kind + data))

    return (b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">IIBBBBB", size, size, 8, 6, 0, 0, 0))
            + chunk(b"IDAT", zlib.compress(bytes(rows), 9)) + chunk(b"IEND", b""))


here = Path(__file__).parent
images = [(s, png(s)) for s in (16, 24, 32, 48, 64, 256)]
offset = 6 + 16 * len(images)
ico = struct.pack("<HHH", 0, 1, len(images))
for size, data in images:
    ico += struct.pack("<BBBBHHII", size % 256, size % 256, 0, 0, 1, 32, len(data), offset)
    offset += len(data)
(here / "icon.ico").write_bytes(ico + b"".join(d for _, d in images))
(here / "icon.png").write_bytes(png(512, 2))
