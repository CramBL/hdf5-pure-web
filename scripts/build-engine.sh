#!/usr/bin/env bash
# Build one WASM engine into public/engines/<channel>/ and record it in manifest.json.
#   build-engine.sh release            # the hdf5-pure release pinned in Cargo.lock
#   build-engine.sh main               # the hdf5-pure main commit pinned in Cargo.lock
#   build-engine.sh main <path>        # hdf5-pure from a local checkout instead
set -euo pipefail

channel="${1:?usage: build-engine.sh <release|main> [hdf5-pure checkout]}"
source="${2:-}"
out="public/engines/$channel"
manifest="public/engines/manifest.json"
wasm="target/wasm32-unknown-unknown/release/hdf5_pure_wasm.wasm"
git_url="https://github.com/CramBL/hdf5-pure"

cargo_args=(build -p hdf5-pure-wasm --release --target wasm32-unknown-unknown)
metadata_args=(--format-version 1 --all-features)

case "$channel" in
  release) source_prefix="registry+" ;;
  main)
    source_prefix="git+"
    cargo_args+=(--no-default-features --features next)
    ;;
  *)
    echo "unknown channel '$channel'" >&2
    exit 1
    ;;
esac

if [[ -n "$source" ]]; then
  [[ "$channel" == main ]] || { echo "only main builds from a checkout" >&2; exit 1; }
  [[ -d "$source" ]] || { echo "no hdf5-pure checkout at $source" >&2; exit 1; }
  patch="patch.\"$git_url\".hdf5-pure.path=\"$source\""
  cargo_args+=(--config "$patch")
  metadata_args+=(--config "$patch")
  source_prefix="path"
  sha="$(git -C "$source" rev-parse HEAD 2>/dev/null || echo local)"
  git -C "$source" diff --quiet 2>/dev/null || sha="$sha-dirty"
  # Patching rewrites Cargo.lock, so restore the committed one.
  cp Cargo.lock "${TMPDIR:-/tmp}/Cargo.lock.bak"
  trap 'cp "${TMPDIR:-/tmp}/Cargo.lock.bak" Cargo.lock' EXIT
else
  cargo_args+=(--locked)
  metadata_args+=(--locked)
fi

package="$(cargo metadata "${metadata_args[@]}" \
  | jq -c --arg prefix "$source_prefix" \
    '.packages[] | select(.name == "hdf5-pure" and ((.source // "path") | startswith($prefix)))')"
version="$(jq -r .version <<< "$package")"
if [[ -z "$source" ]]; then
  case "$channel" in
    release) sha="v$version" ;;
    main) sha="$(jq -r '.source | sub(".*#"; "")' <<< "$package")" ;;
  esac
fi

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
