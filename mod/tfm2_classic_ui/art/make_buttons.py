"""Gera ui/button.png: moldura em pixel art (arte original). O texto vem do i18n."""
import pathlib, struct, zlib

W, H, S = 90, 16, 4  # grade em "pixels de arte" e ampliação

CLEAR, EDGE = (0, 0, 0, 0), (24, 20, 37, 255)
LIGHT, FACE, DARK = (122, 162, 247, 255), (61, 89, 171, 255), (38, 52, 110, 255)


def button():
    g = [[CLEAR] * W for _ in range(H)]

    def rect(x0, y0, x1, y1, c):
        for y in range(y0, y1):
            for x in range(x0, x1):
                g[y][x] = c

    rect(1, 0, W - 1, H, EDGE)
    rect(0, 1, W, H - 1, EDGE)
    rect(1, 1, W - 1, H - 1, FACE)
    rect(1, 1, W - 1, 2, LIGHT)
    rect(1, H - 3, W - 1, H - 1, DARK)
    return g


def png(g):
    raw = b"".join(
        (b"\0" + b"".join(bytes(p) * S for p in row)) * S for row in g
    )

    def chunk(kind, data):
        return struct.pack(">I", len(data)) + kind + data + struct.pack(">I", zlib.crc32(kind + data))

    head = struct.pack(">IIBBBBB", W * S, H * S, 8, 6, 0, 0, 0)
    return b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", head) + chunk(b"IDAT", zlib.compress(raw, 9)) + chunk(b"IEND", b"")


out = pathlib.Path(__file__).resolve().parent.parent / "ui"
out.mkdir(exist_ok=True)
(out / "button.png").write_bytes(png(button()))
print("ok")
