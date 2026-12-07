#!/usr/bin/env bash
# Build one WASM engine into public/engines/<channel>/ and record it in manifest.json.
#   build-engine.sh release            # newest hdf5-pure 0.x from crates.io (per Cargo.lock)
#   build-engine.sh main <path>        # hdf5-pure from a checkout of its main branch
set -euo pipefail

channel="${1:?usage: build-engine.sh <release|main> [hdf5-pure checkout]}"
source="${2:-}"
out="public/engines/$channel"
manifest="public/engines/manifest.json"
wasm="target/wasm32-unknown-unknown/release/hdf5_pure_wasm.wasm"

cargo_args=(build -p hdf5-pure-wasm --release --target wasm32-unknown-unknown)

case "$channel" in
  release)
    version="$(cargo metadata --locked --format-version 1 \
      | jq -r '.packages[] | select(.name == "hdf5-pure") | .version')"
    sha="v$version"
    cargo_args+=(--locked)
    ;;
  main)
    [[ -d "$source" ]] || { echo "main needs a hdf5-pure checkout" >&2; exit 1; }
    patch="patch.crates-io.hdf5-pure.path=\"$source\""
    sha="$(git -C "$source" rev-parse HEAD 2>/dev/null || echo local)"
    git -C "$source" diff --quiet 2>/dev/null || sha="$sha-dirty"
    # Patching rewrites Cargo.lock, so restore the committed one, which pins the release build.
    cp Cargo.lock "${TMPDIR:-/tmp}/Cargo.lock.bak"
    trap 'cp "${TMPDIR:-/tmp}/Cargo.lock.bak" Cargo.lock' EXIT
    cargo_args+=(--config "$patch" --features next)
    version="$(cargo metadata --format-version 1 --config "$patch" \
      | jq -r '.packages[] | select(.name == "hdf5-pure") | .version')"
    ;;
  *)
    echo "unknown channel '$channel'" >&2
    exit 1
    ;;
esac

cargo "${cargo_args[@]}"

rm -rf "$out"
wasm-bindgen --target web --no-typescript --out-dir "$out" "$wasm"
wasm-opt -Oz --enable-bulk-memory --enable-nontrapping-float-to-int --enable-sign-ext \
  --enable-mutable-globals --enable-reference-types --enable-multivalue \
  "$out/hdf5_pure_wasm_bg.wasm" -o "$out/hdf5_pure_wasm_bg.wasm"

[[ -f "$manifest" ]] || echo '{}' > "$manifest"
jq --arg ch "$channel" --arg v "$version" --arg sha "$sha" \
  '.[$ch] = {channel: $ch, version: $v, sha: $sha}' \
  "$manifest" > "$manifest.tmp" && mv "$manifest.tmp" "$manifest"

echo "$channel engine: hdf5-pure $version ($sha) -> $out ($(du -h "$out/hdf5_pure_wasm_bg.wasm" | cut -f1))"
