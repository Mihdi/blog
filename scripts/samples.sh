#!/bin/sh
# Packs every folder of samples/ into a tarball in samples/dist/.
set -eu
cd "$(dirname "$0")/../samples"
mkdir -p dist
for dir in [0-9]*/; do
    name=${dir%/}
    tar -czf "dist/$name.tar.gz" "$name"
done
ls dist
