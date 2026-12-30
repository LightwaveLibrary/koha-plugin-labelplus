#!/bin/sh
# Builds the page and packs koha-plugin-labelplus-<version>.kpz into ./release
set -e
cd "$(dirname "$0")"
here=$(pwd)
(cd ui && npm run core && npm run build)
p=plugin/Koha/Plugin/Community
rm -rf "$p/LabelPlus/dist" && mkdir -p "$p/LabelPlus/dist" release
cp ui/dist/assets/* "$p/LabelPlus/dist/"
cp brand/favicon.ico "$p/LabelPlus/dist/"
cp core/fonts/LICENSE-Liberation.txt ui/src/fonts/LICENSE-Atkinson.txt "$p/LabelPlus/dist/"
version=$(sed -n "s/^our \$VERSION = '\(.*\)';/\1/p" "$p/LabelPlus.pm")
out="$here/release/koha-plugin-labelplus-$version.kpz"
rm -f "$out"
(cd plugin && zip -qr -X "$out" Koha)
echo "$out"
