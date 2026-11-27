"""Draws the images in assets/ for the README and the repository page.

Text is converted to outlines, so the images look the same on every machine and need no
fonts where they are shown. The fonts are the ones of the website (Instrument Sans and
DM Mono); point the script at a directory that holds them:

    python3 -m venv /tmp/tx0-assets && /tmp/tx0-assets/bin/pip install fonttools brotli uharfbuzz
    /tmp/tx0-assets/bin/python assets/src/render.py --fonts ../website/public/fonts
    rsvg-convert -w 1280 -h 640 assets/social-preview.svg -o assets/social-preview.png

The measured times in SPEED come from the corpus runs of 26 and 27 November 2026. Change
them only together with the caption under the chart in README.md.
"""

import argparse
from pathlib import Path

import uharfbuzz as hb
from fontTools.pens.svgPathPen import SVGPathPen
from fontTools.pens.transformPen import TransformPen
from fontTools.ttLib import TTFont

ASSETS = Path(__file__).resolve().parent.parent

# tree, files, cold seconds, warm seconds
SPEED = [
    ("Go, one tree", "6 421 files", 0.27, 0.04),
    ("Go, one tree with vendored code", "18 318 files", 0.73, 0.11),
    ("Python, one tree", "about 21 000 files", 1.06, 0.16),
    ("Python, 13 projects together", "about 43 000 files", 3.2, 0.56),
]

# The website's tokens (src/styles/tokens.css), light and dark.
THEMES = {
    "light": {
        "ink": "#0b0c0e", "muted": "#5d6470", "line": "#0b0c0e", "line_alpha": 0.12,
        "cold": "#1f2de6", "warm": "#008a78",
    },
    "dark": {
        "ink": "#e9ecf1", "muted": "#9aa1ad", "line": "#e9ecf1", "line_alpha": 0.14,
        "cold": "#7480ff", "warm": "#2fa894",
    },
}

# The wordmark of the website (src/components/Wordmark.astro), drawn in a 52 by 28 box.
WORDMARK = """<g fill="none" stroke="{color}" stroke-width="3.4" stroke-linecap="round" stroke-linejoin="round">
    <path d="M6 4v15.5c0 3.4 1.8 5.5 5 5.5"/>
    <path d="M2.2 10.5h8.6"/>
    <path d="M16 10.5l10 14.5M26 10.5l-10 14.5"/>
    <ellipse cx="40.5" cy="14.5" rx="7.2" ry="10.6"/>
    <path d="M36.4 21.4l8.2-13.8"/>
  </g>"""


class Face:
    """A font at one point of its design space, able to turn a line of text into outlines."""

    def __init__(self, path, **axes):
        self.tt = TTFont(path)
        self.glyphs = self.tt.getGlyphSet(location=axes or None)
        self.upem = self.tt["head"].unitsPerEm
        self.hb = hb.Font(hb.Face(hb.Blob(_sfnt(self.tt))))
        if axes:
            self.hb.set_variations(axes)

    def width(self, text, size, tracking=0.0):
        return sum(a for _, _, a in self._shape(text)) * size / self.upem + tracking * size * (len(text) - 1)

    def _shape(self, text):
        buf = hb.Buffer()
        buf.add_str(text)
        buf.guess_segment_properties()
        hb.shape(self.hb, buf, {"kern": True, "liga": False})
        order = self.tt.getGlyphOrder()
        return [(order[i.codepoint], p.x_offset, p.x_advance) for i, p in zip(buf.glyph_infos, buf.glyph_positions)]

    def path(self, text, size, x, y, tracking=0.0, anchor="start"):
        if anchor != "start":
            w = self.width(text, size, tracking)
            x -= w if anchor == "end" else w / 2
        scale = size / self.upem
        pen = SVGPathPen(self.glyphs, ntos=_number)
        cursor = 0.0
        for name, offset, advance in self._shape(text):
            gx = x + (cursor + offset) * scale
            self.glyphs[name].draw(TransformPen(pen, (scale, 0, 0, -scale, gx, y)))
            cursor += advance + tracking * self.upem
        return pen.getCommands()


def _number(v):
    return f"{v:.1f}".rstrip("0").rstrip(".")


def _sfnt(tt):
    from io import BytesIO

    out = BytesIO()
    flavor = tt.flavor
    tt.flavor = None
    tt.save(out)
    tt.flavor = flavor
    return out.getvalue()


def text(face, s, size, x, y, fill, tracking=0.0, anchor="start", opacity=None):
    extra = f' fill-opacity="{opacity}"' if opacity is not None else ""
    return f'<path fill="{fill}"{extra} d="{face.path(s, size, x, y, tracking, anchor)}"/>'


def wordmark(path, color):
    path.write_text(
        '<svg xmlns="http://www.w3.org/2000/svg" viewBox="-2 -1 56 30" width="224" height="120" '
        'role="img" aria-label="tx0">\n  <title>tx0</title>\n  '
        + WORDMARK.format(color=color)
        + "\n</svg>\n"
    )


def speed_chart(path, theme, sans, mono):
    t = THEMES[theme]
    width, left, right = 960, 334, 880
    top, row = 68, 80
    height = top + row * len(SPEED) + 44
    full = 3.5
    scale = (right - left) / full
    parts = [
        f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {width} {height}" width="{width}" height="{height}" role="img" '
        'aria-label="Bar chart: seconds for tx0 check on four trees, cold and warm.">',
        "<title>tx0 check, cold and warm, in seconds</title>",
    ]
    # legend
    parts.append(f'<rect x="{left}" y="13" width="13" height="13" rx="2" fill="{t["cold"]}"/>')
    parts.append(text(sans, "Cold, first run", 17, left + 20, 26, t["ink"]))
    lx = left + 20 + sans.width("Cold, first run", 17) + 28
    parts.append(f'<rect x="{lx:.1f}" y="13" width="13" height="13" rx="2" fill="{t["warm"]}"/>')
    parts.append(text(sans, "Warm, nothing changed", 17, lx + 20, 26, t["ink"]))
    # grid and axis
    bottom = top + row * len(SPEED)
    for s in range(0, 4):
        gx = left + s * scale
        parts.append(
            f'<line x1="{gx:.1f}" y1="{top - 8}" x2="{gx:.1f}" y2="{bottom}" stroke="{t["line"]}" '
            f'stroke-opacity="{t["line_alpha"]}" stroke-width="1"/>'
        )
        parts.append(text(mono, f"{s} s", 15, gx, bottom + 26, t["muted"], anchor="middle"))
    # rows
    for i, (tree, files, cold, warm) in enumerate(SPEED):
        y = top + i * row
        parts.append(text(sans, tree, 19, 4, y + 24, t["ink"]))
        parts.append(text(sans, files, 16, 4, y + 48, t["muted"]))
        for j, (value, color) in enumerate(((cold, t["cold"]), (warm, t["warm"]))):
            by = y + 9 + j * 26
            bw = max(value * scale, 2)
            parts.append(f'<rect x="{left}" y="{by}" width="{bw:.1f}" height="19" rx="2" fill="{color}"/>')
            parts.append(text(mono, f"{value:g} s", 15, left + bw + 8, by + 14.5, t["ink"]))
    parts.append("</svg>")
    path.write_text("\n".join(parts) + "\n")


def social(path, sans_display, sans, mono, mono_medium):
    ink, muted = "#0b0c0e", "#5d6470"
    parts = [
        '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 1280 640" width="1280" height="640">',
        "<defs>",
        '<radialGradient id="glow" cx="0" cy="0" r="1" gradientUnits="userSpaceOnUse" '
        'gradientTransform="translate(700 96) scale(620 470)">',
        '<stop offset="0" stop-color="#9299e8"/><stop offset="1" stop-color="#c3c8e9"/>',
        "</radialGradient>",
        '<filter id="shadow" x="-20%" y="-20%" width="140%" height="160%">',
        '<feDropShadow dx="0" dy="24" stdDeviation="22" flood-color="#000" flood-opacity="0.35"/>',
        "</filter>",
        "</defs>",
        '<rect width="1280" height="640" fill="#eef0f3"/>',
        # wordmark, top left
        f'<g transform="translate(80 64) scale(1.5)">{WORDMARK.format(color=ink)}</g>',
    ]
    # headline, as on the website
    for k, line in enumerate(("A static analyzer", "for editors, agents", "and CI")):
        parts.append(text(sans_display, line, 64, 78, 236 + k * 70, ink, tracking=-0.034))
    lead = ("Checks Go, Python, JavaScript, TypeScript, Java and C",
            "on every edit, agent change and pull request.")
    for k, line in enumerate(lead):
        parts.append(text(sans, line, 22, 80, 470 + k * 32, muted))
    parts.append(text(sans, "Open source, MIT or Apache-2.0", 18, 80, 576, ink))
    # panel with the terminal card
    parts.append('<rect x="760" y="64" width="440" height="512" rx="8" fill="url(#glow)"/>')
    cx, cy, cw, ch = 800, 196, 420, 248
    parts.append(f'<rect x="{cx}" y="{cy}" width="{cw}" height="{ch}" rx="6" fill="#0c0e12" filter="url(#shadow)"/>')
    parts.append(text(mono, "$", 15, cx + 24, cy + 40, "#8c97ff"))
    parts.append(text(mono, "tx0 check", 15, cx + 40, cy + 40, "#d9dde5"))
    chip_w = mono.width("exit 1", 12) + 20
    parts.append(f'<rect x="{cx + cw - 24 - chip_w:.1f}" y="{cy + 24}" width="{chip_w:.1f}" height="22" rx="11" fill="#f2b252" fill-opacity="0.16"/>')
    parts.append(text(mono, "exit 1", 12, cx + cw - 24 - chip_w / 2, cy + 39, "#f2b252", anchor="middle"))
    findings = (("self-assignment", "api/order.go:14"),
                ("lost-cancel", "api/order.go:19"),
                ("duplicate-condition", "jobs/retry.py:6"))
    for k, (rule, loc) in enumerate(findings):
        ly = cy + 84 + k * 30
        parts.append(f'<circle cx="{cx + 28}" cy="{ly - 5}" r="3.5" fill="#f2b252"/>')
        parts.append(text(mono_medium, rule, 15, cx + 42, ly, "#f2b252"))
        parts.append(text(mono, loc, 15, cx + 42 + mono_medium.width(rule, 15) + 10, ly, "#d9dde5"))
    parts.append(f'<line x1="{cx + 24}" y1="{cy + 182}" x2="{cx + cw - 24}" y2="{cy + 182}" stroke="#ffffff" stroke-opacity="0.1"/>')
    parts.append(text(mono, "3 findings in 2 files;", 14, cx + 24, cy + 212, "#5fd0bf"))
    parts.append(text(mono, "8 files checked, 0 from the cache", 14, cx + 24, cy + 232, "#5fd0bf"))
    parts.append("</svg>")
    path.write_text("\n".join(parts) + "\n")


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--fonts", required=True, type=Path)
    fonts = parser.parse_args().fonts
    sans = Face(fonts / "instrument-sans.woff2", wght=400, wdth=100)
    display = Face(fonts / "instrument-sans.woff2", wght=500, wdth=96)
    mono = Face(fonts / "dm-mono-400.woff2")
    mono_medium = Face(fonts / "dm-mono-500.woff2")
    for theme in THEMES:
        wordmark(ASSETS / f"tx0-{theme}.svg", THEMES[theme]["ink"])
        speed_chart(ASSETS / f"speed-{theme}.svg", theme, sans, mono)
    social(ASSETS / "social-preview.svg", display, sans, mono, mono_medium)


if __name__ == "__main__":
    main()
