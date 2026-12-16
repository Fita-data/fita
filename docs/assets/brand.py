"""Draws docs/assets/logo.svg and docs/assets/social-preview.svg with the
letters as paths, so they do not depend on the font being installed.

    pip install fonttools brotli
    python docs/assets/brand.py crates/fita-report/assets/sora-latin.woff2 docs/assets
    resvg docs/assets/social-preview.svg docs/assets/social-preview.png

Colours are those of crates/fita-report/assets/tokens.css; OUT_BAND is the
sage made lighter to stand out on the dark band.
"""
import sys

from fontTools.pens.svgPathPen import SVGPathPen
from fontTools.pens.transformPen import TransformPen
from fontTools.ttLib import TTFont
from fontTools.varLib import instancer

font_path, out = sys.argv[1], sys.argv[2]
base = TTFont(font_path)
upem = base["head"].unitsPerEm


def instance(weight):
    return instancer.instantiateVariableFont(TTFont(font_path), {"wght": weight})


def text_path(font, text, size, x, y, letter_spacing=0.0):
    """SVG path data of `text` at (x, y) baseline, and the advance width."""
    glyphs = font.getGlyphSet()
    cmap = font.getBestCmap()
    scale = size / upem
    pen = SVGPathPen(glyphs)
    cursor = 0.0
    for ch in text:
        name = cmap[ord(ch)]
        tpen = TransformPen(pen, (scale, 0, 0, -scale, x + cursor * scale, y))
        glyphs[name].draw(tpen)
        cursor += glyphs[name].width + letter_spacing * upem
    return pen.getCommands(), cursor * scale


def rounded(d):
    out = []
    for token in d.replace("M", " M ").replace("L", " L ").replace("Q", " Q ").replace("C", " C ").replace("Z", " Z ").split():
        try:
            out.append(f"{float(token):.1f}".rstrip("0").rstrip("."))
        except ValueError:
            out.append(token)
    return " ".join(out).replace(" M ", "M").replace(" L ", "L")


semi = instance(600)
regular = instance(400)

BRAND = "#243554"
OUT = "#488456"
BAND_INK = "#F9FAFC"
BAND_MUTED = "#BAC5D8"
OUT_BAND = "#8CC49A"

# Logo: "fita" and a sage dot, on a transparent background.
size = 96
d, width = text_path(semi, "fita", size, 0, 76, -0.01)
dot_r = 10
w = width + 6 + 2 * dot_r + 4
logo = f"""<svg xmlns="http://www.w3.org/2000/svg" viewBox="-2 -4 {w:.0f} 84" width="{w:.0f}" height="84" role="img" aria-label="fita">
  <path fill="{BRAND}" d="{rounded(d)}"/>
  <circle fill="{OUT}" cx="{width + 6 + dot_r:.1f}" cy="{76 - dot_r:.1f}" r="{dot_r}"/>
</svg>
"""
open(f"{out}/logo.svg", "w").write(logo)

# Social preview, 1280x640.
W, H = 1280, 640
big = 220
d_big, w_big = text_path(semi, "fita", big, 120, 330, -0.01)
r_big = 22
lines = ["Explainable entity resolution and golden records", "for messy customer and supplier data."]
tag = []
for i, line in enumerate(lines):
    d_line, _ = text_path(regular, line, 40, 124, 430 + i * 56)
    tag.append(f'<path fill="{BAND_MUTED}" d="{rounded(d_line)}"/>')
prompt, pw = text_path(semi, "$", 30, 124, 572)
cmd, _ = text_path(regular, "fita explain customers cus_00001", 30, 124 + pw + 16, 572)
social = f"""<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {W} {H}" width="{W}" height="{H}">
  <rect width="{W}" height="{H}" fill="{BRAND}"/>
  <path fill="{BAND_INK}" d="{rounded(d_big)}"/>
  <circle fill="{OUT_BAND}" cx="{120 + w_big + 14 + r_big:.1f}" cy="{330 - r_big:.1f}" r="{r_big}"/>
  {chr(10).join('  ' + t for t in tag).strip()}
  <rect x="104" y="530" width="720" height="62" rx="10" fill="#1A2740"/>
  <path fill="{OUT_BAND}" d="{rounded(prompt)}"/>
  <path fill="{BAND_INK}" d="{rounded(cmd)}"/>
</svg>
"""
open(f"{out}/social-preview.svg", "w").write(social)
print(len(logo), len(social))
