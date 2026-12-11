"""Derive the "Fuseau Dial" fonts from Cormorant Garamond (SIL OFL 1.1).

Watch dials use full-height lining numerals, but Cormorant's default figures
are old-style, and iced/cosmic-text cannot switch OpenType features. This
script maps the digit code points straight to the lining glyphs (`.lf`) and
renames the family, as the OFL asks for modified versions.

Usage (needs fontTools):  python tools/make_dial_font.py
"""

from pathlib import Path

from fontTools.ttLib import TTFont

FONTS = Path(__file__).resolve().parent.parent / "assets" / "fonts"
FAMILY = "Fuseau Dial"
SOURCES = {
    "CormorantGaramond-SemiBoldItalic.ttf": ("SemiBold Italic", "FuseauDial-SemiBoldItalic.ttf"),
    "CormorantGaramond-SemiBold.ttf": ("SemiBold", "FuseauDial-SemiBold.ttf"),
}
DIGITS = ["zero", "one", "two", "three", "four", "five", "six", "seven", "eight", "nine"]


def derive(src: Path, subfamily: str, dst: Path) -> None:
    font = TTFont(src)
    glyphs = set(font.getGlyphOrder())
    for table in font["cmap"].tables:
        if not table.isUnicode():
            continue
        for i, name in enumerate(DIGITS):
            lining = f"{name}.lf"
            if ord("0") + i in table.cmap and lining in glyphs:
                table.cmap[ord("0") + i] = lining

    ps = f"FuseauDial-{subfamily.replace(' ', '')}"
    names = font["name"]
    for rec in list(names.names):
        if rec.nameID in (1, 16):
            names.setName(FAMILY, rec.nameID, rec.platformID, rec.platEncID, rec.langID)
        elif rec.nameID == 4:
            names.setName(f"{FAMILY} {subfamily}", 4, rec.platformID, rec.platEncID, rec.langID)
        elif rec.nameID in (3, 6):
            names.setName(ps, rec.nameID, rec.platformID, rec.platEncID, rec.langID)
    font.save(dst)
    print(f"wrote {dst.name}")


if __name__ == "__main__":
    for src, (subfamily, dst) in SOURCES.items():
        derive(FONTS / src, subfamily, FONTS / dst)
