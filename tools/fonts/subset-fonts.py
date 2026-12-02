"""Réduit les polices embarquées d'Azuria à ce qui sert (docs/techno.md, polices).

Les fichiers d'origine (Google Fonts, OFL ; Material Symbols, Apache-2.0) sont téléchargés depuis leur source
officielle, puis réduits avec fontTools en gardant leurs axes variables :
- Google Sans Flex et Rubik : latin, latin étendu courant et ponctuation ;
- Material Symbols Rounded : seulement les icônes de tools/fonts/icons.txt, par point de code (pas par ligature,
  sinon la fermeture des ligatures garde presque toute la police).

Écrit src/shell/assets/fonts/*.ttf et src/shell/qml/Icons.qml (nom d'icône → caractère).
Usage : python tools/fonts/subset-fonts.py   (nécessite : pip install fonttools brotli)
"""
import pathlib
import tempfile
import urllib.request

from fontTools import subset

ROOT = pathlib.Path(__file__).resolve().parents[2]
OUT = ROOT / "src" / "shell" / "assets" / "fonts"
ICONS = ROOT / "tools" / "fonts" / "icons.txt"
QML = ROOT / "src" / "shell" / "qml" / "Icons.qml"

GF = "https://raw.githubusercontent.com/google/fonts/main/ofl"
MSR = "https://raw.githubusercontent.com/google/material-design-icons/master/variablefont"
SOURCES = {
    "GoogleSansFlex.ttf": f"{GF}/googlesansflex/GoogleSansFlex%5BROND,opsz,slnt,wdth,wght%5D.ttf",
    "Rubik.ttf": f"{GF}/rubik/Rubik%5Bwght%5D.ttf",
    "MaterialSymbolsRounded.ttf": f"{MSR}/MaterialSymbolsRounded%5BFILL,GRAD,opsz,wght%5D.ttf",
}
CODEPOINTS = f"{MSR}/MaterialSymbolsRounded%5BFILL,GRAD,opsz,wght%5D.codepoints"
LICENSES = {
    "OFL-GoogleSansFlex.txt": f"{GF}/googlesansflex/OFL.txt",
    "OFL-Rubik.txt": f"{GF}/rubik/OFL.txt",
    "LICENSE-MaterialSymbols.txt": "https://raw.githubusercontent.com/google/material-design-icons/master/LICENSE",
}
LATIN = ("U+0000-00FF,U+0131,U+0152-0153,U+02BB-02BC,U+02C6,U+02DA,U+02DC,U+2000-206F,U+2074,U+20AC,"
         "U+2122,U+2190-2199,U+2212,U+2215,U+2248,U+2260,U+2264-2265,U+FEFF,U+FFFD")


def fetch(url: str, dest: pathlib.Path) -> pathlib.Path:
    print("téléchargement", url)
    urllib.request.urlretrieve(url, dest)
    return dest


def run_subset(src: pathlib.Path, dst: pathlib.Path, unicodes: str) -> None:
    options = subset.Options()
    options.layout_features = ["*"]
    options.name_IDs = ["*"]
    options.notdef_outline = True
    font = subset.load_font(str(src), options)
    subsetter = subset.Subsetter(options)
    subsetter.populate(unicodes=subset.parse_unicodes(unicodes))
    subsetter.subset(font)
    # Sans « instances nommées » : Qt garde une copie complète de la police pour chacune (18 pour Google Sans Flex,
    # soit ~45 Mo de mémoire privée, mesuré le 2 décembre 2026). Les axes variables restent réglables.
    if "fvar" in font:
        font["fvar"].instances = []
    subset.save_font(font, str(dst), options)
    font.close()
    print(f"{dst.name} : {src.stat().st_size // 1024} Kio → {dst.stat().st_size // 1024} Kio")


def main() -> None:
    OUT.mkdir(parents=True, exist_ok=True)
    names = [l.strip() for l in ICONS.read_text(encoding="utf-8").splitlines() if l.strip() and not l.startswith("#")]
    with tempfile.TemporaryDirectory() as tmp:
        tmp = pathlib.Path(tmp)
        points = {}
        for line in fetch(CODEPOINTS, tmp / "codepoints").read_text(encoding="utf-8").splitlines():
            if line.strip():
                name, cp = line.split()
                points[name] = int(cp, 16)
        missing = [n for n in names if n not in points]
        if missing:
            raise SystemExit(f"icônes inconnues : {', '.join(missing)}")
        for out_name, url in SOURCES.items():
            src = fetch(url, tmp / out_name)
            if out_name.startswith("MaterialSymbols"):
                unicodes = ",".join(f"U+{points[n]:04X}" for n in names) + ",U+0020"
            else:
                unicodes = LATIN
            run_subset(src, OUT / out_name, unicodes)
        for out_name, url in LICENSES.items():
            fetch(url, OUT / out_name)

    backslash = chr(92)  # échappement JavaScript \uXXXX dans le QML généré
    entries = ",\n".join(f'        "{n}": "{backslash}u{points[n]:04x}"' for n in names)
    QML.write_text(
        "pragma Singleton\nimport QtQuick\n\n"
        "// Généré par tools/fonts/subset-fonts.py : ne pas modifier à la main.\n"
        "// Nom d'icône Material Symbols → caractère de la police réduite.\n"
        "QtObject {\n    readonly property var codepoints: ({\n" + entries + "\n    })\n}\n",
        encoding="utf-8", newline="\n")
    print(f"{QML.relative_to(ROOT)} : {len(names)} icônes")


if __name__ == "__main__":
    main()
