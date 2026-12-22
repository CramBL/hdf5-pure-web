# Changelog

Entries go under the date they land on `trunk`, newest first.

## 2026-12-22

- Fix datasets with array types and nested compounds failing to open

## 2026-12-15

- Deploy only the hdf5-pure versions pinned in Cargo.lock, updated by pull requests that merge once CI passes
- Show how many commits the main engine is behind hdf5-pure main
- Fail the deploy when the main engine doesn't build

## 2026-12-07

- Browse and plot local HDF5 files in the browser with hdf5-pure compiled to WebAssembly
- Switch between the latest hdf5-pure release and its main branch without reopening the file
- Try the viewer with a bundled sample file
