<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="artwork/hdf5-pure-web-logo-dark.svg" />
    <source media="(prefers-color-scheme: light)" srcset="artwork/hdf5-pure-web-logo-light.svg" />
    <img alt="hdf5-pure-web" src="artwork/hdf5-pure-web-logo-light.svg" width="460" />
  </picture>
</p>

<h3 align="center">👉 <a href="https://crambl.github.io/hdf5-pure-web/">Open the viewer in your browser</a> 👈</h3>

A client-side HDF5 viewer like [myHDF5](https://myhdf5.hdfgroup.org/), built on
[`hdf5-pure`](https://github.com/CramBL/hdf5-pure) compiled to WebAssembly and
[H5Web](https://github.com/silx-kit/h5web).

- Files stay in the browser. The viewer reads only the parts of a file it needs, so large files
  don't have to fit in memory.
- The engine can be switched between the latest `hdf5-pure` release on crates.io and its `main`
  branch while a file is open.

## Development

The toolchain (Rust with the wasm32 target, `wasm-bindgen`, `wasm-opt`, Node and `pnpm`) runs in
a container. You need [`just`](https://just.systems) and `podman`. The lint recipes also need `uv`
and `zizmor`.

```sh
just install          # install the pnpm dependencies
just engines          # build both WASM engines from the versions pinned in Cargo.lock
just sample           # generate public/samples/sample.h5
just dev              # serve on http://localhost:5173
```

`just` lists every recipe. The main ones:

| Recipe | What it does |
|--------|--------------|
| `just ci` | Run everything CI runs, in the same order |
| `just check` | Check formatting, run clippy (native and wasm32) and type-check the TypeScript |
| `just test` | Run the Rust tests |
| `just e2e` | Run the Playwright tests against the production build |
| `just prose` | Run Vale on the lines and commit messages added since `origin/trunk` |
| `just zizmor` | Lint the GitHub workflows with `zizmor` |
| `just python` | Run ruff and pytest on `scripts/python` |
| `just update-hdf5-pure` | Move the pinned `hdf5-pure` release and main commit in `Cargo.lock` to the newest |
| `just engine-local` | Build the `main` engine from your `../hdf5-pure` checkout |

Set `HDF5_PURE_DIR` to point `just engine-local` at a checkout other than `../hdf5-pure`.

## Architecture

```mermaid
flowchart LR
    app["React app and H5Web<br/>src/"] -->|requests| worker["Web Worker<br/>src/worker/"]
    worker --> engine["WASM engine<br/>crates/hdf5-pure-wasm"]
    engine --> lib["hdf5-pure"]
    engine -->|"Blob.slice + FileReaderSync"| file[("local file")]
```

H5Web draws the file tree, the metadata and the plots. `src/provider/Hdf5PureApi.ts` is the H5Web
data provider: it sends each request to a Web Worker and waits for the reply before sending the
next. The worker loads the selected engine, which opens the file with `hdf5-pure` and reads byte
ranges from it as they're needed.

`crates/sample-file` writes the sample file that the Rust tests, the Playwright tests and the
"Try a sample file" button use.

The `next` feature, with `--no-default-features`, builds the engine against `hdf5-pure` main.
`crates/hdf5-pure-wasm/src/compat.rs` holds the API differences between that and the latest
release.

## Deployment

`Cargo.lock` pins both `hdf5-pure` versions the site ships: the crates.io release and a commit on
main. CI builds and tests exactly those, and its `deploy` job publishes the site to GitHub Pages
after every green run on `trunk`. A failed run leaves the last good site in place.

`.github/workflows/update-hdf5-pure.yml` runs on the `hdf5-pure-push` and `hdf5-pure-release`
dispatches that `hdf5-pure` sends, and daily. It runs `just update-hdf5-pure` and opens a pull
request from a GitHub App, which merges itself once `ci-ci-guard` passes. A pull request that stays
red means `hdf5-pure` main broke the engine and `compat.rs` needs to catch up. The App's Client ID
and private key live in the `BOT_CLIENT_ID` variable and the `BOT_PRIVATE_KEY` secret.

## License

Licensed under either of [Apache License, Version 2.0](LICENSE-APACHE) or [MIT license](LICENSE-MIT)
at your option.
