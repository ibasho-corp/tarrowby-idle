#!/usr/bin/env bash
# Builds the web game for players, as one zip to upload (itch.io):
#
#   bash scripts/web-build.sh
#
# It is `cargo shuyi export web --release` (the program run through wasm-opt,
# the files in a pack beside it), and then the page's own icon, which the
# engine's page has no place for: without one a browser asks the server for
# favicon.ico and shows a blank sheet on the tab. Where the zip is comes last.
set -euo pipefail

root=$(cd "$(dirname "$0")/.." && pwd -P)
cd "$root"
out=dist/export/web
cargo shuyi export web --release

folders=("$out"/*/index.html)
page=${folders[0]}
if [ "${#folders[@]}" -ne 1 ] || [ ! -f "$page" ]; then
    echo "web-build: one index.html was expected under $out" >&2
    exit 1
fi
folder=$(dirname "$page")
cp crates/game/icon/64.png "$folder/icon.png"
python3 - "$page" "$out" <<'PY' || exit 1
import pathlib, sys, zipfile

page, out = map(pathlib.Path, sys.argv[1:])
text = page.read_text(encoding="utf-8")
link = '<link rel="icon" type="image/png" href="icon.png">'
mark = "</title>"
if text.count(mark) != 1:
    sys.exit("web-build: the engine's page has no place for the icon")
if link not in text:
    page.write_text(text.replace(mark, f"{mark}\n{link}"), encoding="utf-8", newline="\n")
zips = list(out.glob("*.zip"))
if len(zips) != 1:
    sys.exit(f"web-build: one zip was expected in {out}")
with zipfile.ZipFile(zips[0], "w", zipfile.ZIP_DEFLATED) as made:
    for file in sorted(page.parent.rglob("*")):
        if file.is_file():
            made.write(file, file.relative_to(page.parent).as_posix())
print(zips[0])
PY
