"""Gives the display face lining figures of one width, drawn from the body
face's: its own are old-style, and its 1 is a small capital I, which reads as a
letter beside a skill's name. Both faces are under the SIL Open Font License.
Run it from the game's folder, with fontTools, then bake the faces again
(docs/design/look.md, Letters):

    python files-src/numerals.py
"""
from fontTools.pens.transformPen import TransformPen
from fontTools.pens.ttGlyphPen import TTGlyphPen
from fontTools.ttLib import TTFont

HEIGHT, SIDE = 650, 26  # a figure's height, just under a capital's, and its sides
display, body = (TTFont(f"files-src/{name}.ttf") for name in ("display", "body"))
figures = [body.getBestCmap()[ord(c)] for c in "0123456789"]
shapes = [body["glyf"][name] for name in figures]
scale = HEIGHT / max(g.yMax for g in shapes)
width = round(max(g.xMax - g.xMin for g in shapes) * scale) + 2 * SIDE
for name, shape, char in zip(figures, shapes, "0123456789"):
    pen = TTGlyphPen(None)
    left = (width - (shape.xMax - shape.xMin) * scale) / 2 - shape.xMin * scale
    body.getGlyphSet()[name].draw(TransformPen(pen, (scale, 0, 0, scale, left, 0)))
    to = display.getBestCmap()[ord(char)]
    glyph = pen.glyph()
    glyph.recalcBounds(display["glyf"])
    display["glyf"][to] = glyph
    display["hmtx"][to] = (width, glyph.xMin)
display.save("files-src/display.ttf")
