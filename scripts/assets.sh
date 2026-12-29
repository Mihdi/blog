#!/bin/sh
# Builds what the browser downloads: the style sheet and the WebAssembly client.
# Needs the wasm32-unknown-unknown target and the wasm-bindgen CLI; wasm-opt
# makes the result smaller when it is installed.
set -eu
cd "$(dirname "$0")/.."
out=crates/web/assets
cat "$out"/css/*.css > "$out/site.css"

cargo build -p client --target wasm32-unknown-unknown --profile wasm --locked
wasm-bindgen --target web --no-typescript --out-dir "$out/client" \
    "${CARGO_TARGET_DIR:-target}/wasm32-unknown-unknown/wasm/client.wasm"
if command -v wasm-opt > /dev/null; then
    wasm-opt -Oz --enable-bulk-memory --enable-nontrapping-float-to-int \
        --enable-sign-ext --enable-mutable-globals --enable-reference-types \
        "$out/client/client_bg.wasm" -o "$out/client/client_bg.wasm"
fi
cp "$out/js/start.js" "$out/client/start.js"
ls -l "$out/client"
