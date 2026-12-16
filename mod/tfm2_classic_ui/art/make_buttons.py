"""Gera ui/btn_0..4.png: botões em pixel art com fonte 5x7 própria (arte original)."""
import pathlib, struct, zlib

W, H, S = 90, 16, 4  # grade em "pixels de arte" e ampliação

FONT = {
    "A": "01110 10001 10001 11111 10001 10001 10001",
    "C": "01111 10000 10000 10000 10000 10000 01111",
    "E": "11111 10000 10000 11110 10000 10000 11111",
    "G": "01111 10000 10000 10111 10001 10001 01110",
    "I": "11111 00100 00100 00100 00100 00100 11111",
    "M": "10001 11011 10101 10101 10001 10001 10001",
    "N": "10001 11001 11001 10101 10011 10011 10001",
    "O": "01110 10001 10001 10001 10001 10001 01110",
    "P": "11110 10001 10001 11110 10000 10000 10000",
    "S": "01111 10000 10000 01110 00001 00001 11110",
    "T": "11111 00100 00100 00100 00100 00100 00100",
    "Y": "10001 10001 01010 00100 00100 00100 00100",
}
# Mesma ordem de GROUPS em src/lib.rs.
LABELS = ["TEAM", "MANAGEMENT", "COMPETITION", "GAME", "SYSTEM"]

CLEAR, EDGE = (0, 0, 0, 0), (24, 20, 37, 255)
LIGHT, FACE, DARK = (122, 162, 247, 255), (61, 89, 171, 255), (38, 52, 110, 255)
TEXT, SHADOW = (255, 255, 255, 255), (24, 20, 37, 255)


def button(label):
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
    left = (W - (len(label) * 6 - 1)) // 2
    for off, color in ((1, SHADOW), (0, TEXT)):
        for i, ch in enumerate(label):
            for y, row in enumerate(FONT[ch].split()):
                for x, bit in enumerate(row):
                    if bit == "1":
                        g[4 + y + off][left + i * 6 + x + off] = color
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
for i, label in enumerate(LABELS):
    (out / f"btn_{i}.png").write_bytes(png(button(label)))
print("ok")
