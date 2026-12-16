"""Gera preview.png (capa da Workshop): pixel art original, sem arte de nenhum jogo."""
import pathlib, struct, zlib

N, S = 128, 4  # grade em "pixels de arte" e ampliação (512x512)

FONT = {
    "A": "01110 10001 10001 11111 10001 10001 10001",
    "C": "01111 10000 10000 10000 10000 10000 01111",
    "I": "11111 00100 00100 00100 00100 00100 11111",
    "L": "10000 10000 10000 10000 10000 10000 11111",
    "S": "01111 10000 10000 01110 00001 00001 11110",
    "U": "10001 10001 10001 10001 10001 10001 01110",
}

g = [[(59, 42, 84)] * N for _ in range(N)]


def rect(x, y, w, h, color):
    for row in g[y : y + h]:
        row[x : x + w] = [color] * w


def text(word, y, scale):
    x0 = (N - (len(word) * 6 - 1) * scale) // 2
    for off, color in ((1, (24, 20, 37)), (0, (255, 255, 255))):
        for i, ch in enumerate(word):
            if ch == " ":
                continue
            for dy, row in enumerate(FONT[ch].split()):
                for dx, bit in enumerate(row):
                    if bit == "1":
                        rect(x0 + (i * 6 + dx) * scale + off, y + dy * scale + off, scale, scale, color)


# céu do entardecer e gramado
for y, color in ((36, (122, 58, 90)), (56, (178, 74, 79)), (70, (222, 100, 60)), (82, (240, 148, 70))):
    rect(0, y, N, N - y, color)
rect(0, 100, N, 28, (32, 36, 64))
rect(0, 98, N, 2, (104, 130, 60))
# casa em corte, com telhado em degraus
for i in range(12):
    rect(46 - i * 2, 40 + i, 36 + i * 4, 1, (150, 52, 56))
rect(26, 52, 76, 46, (102, 100, 108))
rect(26, 74, 76, 2, (70, 40, 35))
for x, y, shirt in ((34, 63, (87, 190, 120)), (58, 63, (80, 130, 220)), (84, 63, (230, 200, 80)),
                    (44, 85, (220, 90, 140)), (74, 85, (240, 240, 240))):
    rect(x + 1, y, 5, 5, (240, 196, 160))
    rect(x + 1, y, 5, 2, (60, 40, 40))
    rect(x, y + 5, 7, 6, shirt)
# barra de botões
rect(0, 106, N, 22, (24, 20, 37))
for i in range(5):
    x = 3 + i * 25
    rect(x, 111, 22, 12, (61, 89, 171))
    rect(x, 111, 22, 2, (122, 162, 247))
    rect(x, 121, 22, 2, (38, 52, 110))

text("CLASSIC", 6, 2)
text("UI", 23, 2)

raw = b"".join((b"\0" + b"".join(bytes(p) * S for p in row)) * S for row in g)


def chunk(kind, data):
    return struct.pack(">I", len(data)) + kind + data + struct.pack(">I", zlib.crc32(kind + data))


head = struct.pack(">IIBBBBB", N * S, N * S, 8, 2, 0, 0, 0)
out = pathlib.Path(__file__).resolve().parent.parent / "preview.png"
out.write_bytes(b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", head) + chunk(b"IDAT", zlib.compress(raw, 9)) + chunk(b"IEND", b""))
