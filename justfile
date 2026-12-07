set shell := ["bash", "-euo", "pipefail", "-c"]

# Lint prose in docs, comments and commit messages with vale
mod prose "scripts/prose.just"
# Format, lint and test the Python tooling under scripts/python
mod python "scripts/python.just"

image := "localhost/hdf5-pure-web-dev:" + `sha256sum Containerfile rust-toolchain.toml | sha256sum | cut -c1-12`
engine := "podman"
# Local hdf5-pure checkout used for the `main` engine.
hdf5_pure_dir := env("HDF5_PURE_DIR", justfile_directory() / ".." / "hdf5-pure")
dev_port := "5173"
playwright_image := "mcr.microsoft.com/playwright:v" + `jq -r '.devDependencies["@playwright/test"]' package.json` + "-noble"

base := engine + " run --rm --init --userns=keep-id -e HOME=/tmp -v " + quote(justfile_directory()) + ":/work"
run := base + " " + image

[default]
_default:
    @just --list

# Build the toolchain container image (no-op when up to date)
image:
    {{ engine }} image exists {{ image }} || {{ engine }} build -t {{ image }} -f Containerfile .

# Open a shell in the toolchain container
shell: image
    {{ base }} -it {{ image }} bash

# Run any command in the toolchain container
[positional-arguments]
x *CMD: image
    {{ run }} "$@"

install: image
    {{ run }} pnpm install --frozen-lockfile

# Build both WASM engines: release from crates.io, main from the local hdf5-pure checkout
engines: engine-release engine-main

engine-release: image
    {{ run }} scripts/build-engine.sh release

engine-main: image
    {{ base }} -v {{ quote(hdf5_pure_dir) }}:/hdf5-pure:ro {{ image }} scripts/build-engine.sh main /hdf5-pure

# Generate public/samples/sample.h5, the viewer's "Try a sample file"
sample: image
    {{ run }} cargo run -q --release --locked -p sample-file -- public/samples/sample.h5

# Dev server with hot reload on http://localhost:5173
dev: image
    {{ base }} -it -p {{ dev_port }}:{{ dev_port }} {{ image }} pnpm dev --host 0.0.0.0 --port {{ dev_port }} --strictPort

build: image
    {{ run }} pnpm build

# Browser smoke test of the production build (needs `just engines sample` first)
e2e *ARGS: build
    {{ engine }} run --rm --init --userns=keep-id -e HOME=/tmp -e CI=1 --ipc=host \
        -v {{ quote(justfile_directory()) }}:/work -w /work {{ playwright_image }} \
        node node_modules/@playwright/test/cli.js test {{ ARGS }}

test: image
    {{ run }} cargo test --workspace --locked

check: image
    {{ run }} cargo fmt --all --check
    {{ run }} cargo clippy --workspace --all-targets --locked -- -D warnings
    {{ run }} cargo clippy -p hdf5-pure-wasm --target wasm32-unknown-unknown --locked -- -D warnings
    {{ run }} pnpm typecheck

# Lint the GitHub workflows with `zizmor`
zizmor:
    zizmor .github/workflows

fmt: image
    {{ run }} cargo fmt --all

# Bump the version everywhere: just bump <major|minor|patch>
bump level:
    #!/usr/bin/env bash
    set -euo pipefail
    current="$(sed -nE 's/^version = "(.*)"/\1/p' Cargo.toml | head -1)"
    IFS=. read -r major minor patch <<< "$current"
    case "{{ level }}" in
      major) next="$((major + 1)).0.0" ;;
      minor) next="$major.$((minor + 1)).0" ;;
      patch) next="$major.$minor.$((patch + 1))" ;;
      *) echo "usage: just bump <major|minor|patch>" >&2; exit 1 ;;
    esac
    sed -i -E "0,/^version = \".*\"/s//version = \"$next\"/" Cargo.toml
    sed -i -E "0,/\"version\": \".*\"/s//\"version\": \"$next\"/" package.json
    sed -i -E "s/^## Unreleased$/## Unreleased\n\n## $next - $(date -u +%F)/" CHANGELOG.md
    for name in $(sed -nE 's/^name = "(.*)"/\1/p' crates/*/Cargo.toml); do
      sed -i -E "/^name = \"$name\"$/{n;s/^version = \".*\"/version = \"$next\"/}" Cargo.lock
    done
    echo "$current -> $next"
