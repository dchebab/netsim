#!/bin/bash
# Publish web/ to the gh-pages branch with every file reference stamped ?v=<commit>,
# so browsers never mix cached old modules with new ones.
set -e
cd "$(dirname "$0")"
V=$(git rev-parse --short HEAD)
OUT=$(mktemp -d)
cp -r web/. "$OUT/"
cd "$OUT"
sed -i -E "s#(from '\./[A-Za-z0-9_-]+\.js)'#\1?v=$V'#g; s#(import\('\./[A-Za-z0-9_-]+\.js)'#\1?v=$V'#g; s#loadWasm\('netsim\.wasm'\)#loadWasm('netsim.wasm?v=$V')#" *.js
sed -i -E "s#href=\"style\.css\"#href=\"style.css?v=$V\"#; s#src=\"app\.js\"#src=\"app.js?v=$V\"#" index.html
git init -q -b gh-pages && git add -A
git -c user.name=dchebab -c user.email=363162825+dchebab@users.noreply.github.com commit -q -m "Publish $V"
T=$(gh auth token -u dchebab)
git -c credential.helper= -c "credential.helper=!f() { echo username=dchebab; echo password=$T; }; f" push -q -f https://github.com/dchebab/uplink.git gh-pages
cd / && rm -rf "$OUT"
echo "published $V"
