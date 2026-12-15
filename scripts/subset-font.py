"""Regenerate the Windows UI fonts with fonttools 4.60.2. See windows/fonts/README.md."""
import hashlib
import sys
from pathlib import Path

from fontTools import subset
from fontTools.ttLib import TTFont
from fontTools.varLib.instancer import instantiateVariableFont


ROOT = Path(__file__).resolve().parents[1]
FAMILY = "Iron Harbor Sans"
SOURCE_SHA = "a3041811a78c361b1de50f953c805e0244951c21c5bd412f7232ef0d899af0da"
SYMBOLS = set("↵▸⚙")  # Provided by Segoe UI Symbol or replaced on Windows.


def generate(source):
    if hashlib.sha256(source.read_bytes()).hexdigest() != SOURCE_SHA:
        raise ValueError("Check the upstream font revision before updating the subset")
    chars = set(map(chr, range(32, 127)))
    for path in (ROOT / "src").rglob("*.rs"):
        chars.update(path.read_text(encoding="utf8"))
    chars -= SYMBOLS | set("\n\r\t")
    options = subset.Options()
    options.name_IDs = ["*"]
    options.name_languages = ["*"]
    source_font = TTFont(source, recalcTimestamp=False)
    missing = set(map(ord, chars)) - source_font.getBestCmap().keys()
    if missing:
        raise ValueError(f"Missing characters: {sorted(missing)}")
    subsetter = subset.Subsetter(options=options)
    subsetter.populate(unicodes=sorted(map(ord, chars)))
    subsetter.subset(source_font)

    for weight, style in [(400, "Regular"), (700, "Bold")]:
        font = instantiateVariableFont(source_font, {"wght": weight}, inplace=False)
        font.recalcTimestamp = False
        names = font["name"]
        names.names = [n for n in names.names if n.nameID in {0, 5, 7, 8, 9, 11, 12, 13, 14}]
        for key, value in {
            1: FAMILY, 2: style, 3: f"IronHarborSans-{style}-1.4",
            4: f"{FAMILY} {style}", 6: f"IronHarborSans-{style}",
        }.items():
            names.setName(value, key, 3, 1, 0x409)
        font["OS/2"].usWeightClass = weight
        font["OS/2"].fsSelection &= ~0x60
        font["OS/2"].fsSelection |= 0x20 if weight == 700 else 0x40
        font["head"].macStyle = 1 if weight == 700 else 0
        out = ROOT / "windows" / "fonts" / f"IronHarborSans-{style}.ttf"
        font.save(out)
        check = TTFont(out)
        assert check["name"].getDebugName(1) == FAMILY
        assert not (set(map(ord, chars)) - check.getBestCmap().keys())
        print(out.name, len(chars), "characters,", out.stat().st_size, "bytes")


if __name__ == "__main__":
    generate(Path(sys.argv[1]))
