# Release preparation

Build with the locked Rust toolchain. On Linux, run `cargo build --locked --release --all-features` followed by `python3 scripts/package.py linux-x64`. On native Windows x64, use the MSVC Rust host and SDK. Set `$env:RUSTFLAGS = '-C target-feature=+crt-static'` in PowerShell, run the same Cargo build, then run `python scripts/package.py windows-x64`.

For an already built GNU cross-target pair, pass `--binary-dir target/x86_64-pc-windows-gnu/release` to the Windows packaging command. This creates a deployable artifact for testing while retaining the distinction between cross-build evidence and a native Windows run. Extract each package into a clean directory and run the divider, transient export and project reopen checks. The ZIP is unsigned. Compare the accompanying SHA-256 checksum before distributing it.

The [GitHub Actions workflow](../.github/workflows/ci.yml) builds, lints, tests and packages native x64 Linux and Windows jobs. The workflow uploads CI artifacts to its own run and does not create GitHub Releases. See the [progress record](PROGRESS.md) for the status of the local verification and platform coverage.
