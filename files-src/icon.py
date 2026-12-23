"""Draws the game's icon, a lit lantern on dark boards, 32 pixels square,
and writes it at sixteen times that beside this:

    python files-src/icon.py

Then `cargo shuyi app-info` makes the window's sizes of it.
"""
import os

from PIL import Image

N, UP = 32, 16
BOARD, SEAM, FLECK, EDGE = "#1c120b", "#0c0704", "#2f2015", "#0e0704"
LIGHT, PALE, COPPER, DARK, WICK = "#f6c088", "#dc9158", "#b06a38", "#7a4322", "#4a2613"
# The flame and its heart: the row and how wide it is there.
FLAME = [(11, 2), (12, 2), (13, 4), (14, 4), (15, 6), (16, 6), *((y, 8) for y in range(17, 21)), (21, 6)]
HEART = [(14, 2), (15, 2), *((y, 4) for y in range(16, 21))]


def rgb(text):
    return tuple(int(text[i : i + 2], 16) for i in (1, 3, 5))


def draw():
    pic = Image.new("RGB", (N, N))
    dot = pic.putpixel
    # The boards behind, warmer near the light.
    for y in range(N):
        for x in range(N):
            ink = SEAM if y % 8 == 7 else FLECK if (x * 7 + y * 3) % 19 == 0 else BOARD
            far = min(1, ((x - 16) ** 2 + (y - 17) ** 2) ** 0.5 / 21)
            warm = (0.22 * (1 - far) ** 2, (240, 130, 45))
            dot((x, y), tuple(round(a + (b - a) * warm[0]) for a, b in zip(rgb(ink), warm[1])))

    def rect(x, y, w, h, ink):
        for at in ((i, j) for j in range(y, y + h) for i in range(x, x + w)):
            dot(at, rgb(ink))

    # The handle, the hood and its brim.
    rect(14, 1, 4, 1, PALE), rect(12, 2, 2, 1, PALE), rect(18, 2, 2, 1, PALE)
    rect(11, 3, 1, 1, PALE), rect(20, 3, 1, 1, PALE)
    rect(11, 4, 10, 3, EDGE), rect(12, 4, 8, 2, PALE)
    rect(8, 6, 16, 3, EDGE), rect(9, 6, 14, 2, COPPER), rect(9, 6, 14, 1, LIGHT)
    rect(7, 8, 18, 2, DARK), rect(7, 8, 18, 1, PALE)
    # The glass, the flame on its wick, the posts.
    rect(7, 10, 18, 16, EDGE), rect(9, 10, 14, 15, "#a8501c"), rect(10, 11, 12, 14, "#d87828")
    for rows, ink in ((FLAME, "#ffd070"), (HEART, "#fffbe0")):
        for y, w in rows:
            rect(16 - w // 2, y, w, 1, ink)
    rect(15, 22, 2, 3, WICK)
    rect(8, 10, 1, 15, COPPER), rect(23, 10, 1, 15, DARK)
    # The foot.
    rect(7, 25, 18, 1, PALE), rect(6, 26, 20, 3, COPPER), rect(6, 26, 20, 1, LIGHT)
    rect(6, 28, 20, 1, DARK), rect(6, 29, 20, 1, EDGE)
    return pic


if __name__ == "__main__":
    out = os.path.join(os.path.dirname(os.path.abspath(__file__)), "icon.png")
    draw().resize((N * UP, N * UP), Image.NEAREST).save(out, optimize=True)
