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
just engines          # build both WASM engines, main from ../hdf5-pure
just sample           # generate public/samples/sample.h5
just dev              # serve on http://localhost:5173
```

`just` lists every recipe. The main ones:

| Recipe | What it does |
|--------|--------------|
| `just check` | Check formatting, run clippy (native and wasm32) and type-check the TypeScript |
| `just test` | Run the Rust tests |
| `just e2e` | Run the Playwright tests against the production build |
| `just prose` | Run Vale on the lines and commit messages added since `origin/trunk` |
| `just zizmor` | Lint the GitHub workflows with `zizmor` |
| `just python` | Run ruff and pytest on `scripts/python` |
| `just bump <major\|minor\|patch>` | Bump the version in `Cargo.toml`, `package.json` and `CHANGELOG.md` |

Set `HDF5_PURE_DIR` to build the `main` engine from a checkout other than `../hdf5-pure`.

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

The `next` feature builds the engine against `hdf5-pure` main. `crates/hdf5-pure-wasm/src/compat.rs`
holds the API differences between that and the latest release.

## Deployment

`.github/workflows/deploy.yml` builds both engines on every push to `trunk` and publishes the site
to GitHub Pages. If the `main` engine fails to build, the site is published with the release engine
only. A `repository_dispatch` of type `hdf5-pure-push` or `hdf5-pure-release` also starts a deploy.

## License

Licensed under either of [Apache License, Version 2.0](LICENSE-APACHE) or [MIT license](LICENSE-MIT)
at your option.
