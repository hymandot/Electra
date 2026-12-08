# Electra

[![Build and verify](https://github.com/hymandot/Electra/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/hymandot/Electra/actions/workflows/ci.yml)

Electra is an offline circuit simulator for linear RLC networks. Its Rust engine powers both a native desktop editor and a headless CLI. Both use the same [netlist dialect](docs/NETLIST.md) and project format.

## Install

Download the Windows x64 ZIP or Linux x64 archive from the [latest release](https://github.com/hymandot/Electra/releases/latest) and extract it with its examples and notices. On Windows, open `electra-gui.exe` or run `.\electra.exe` from PowerShell. On Linux, run `./electra-gui` with the system's GTK 3 libraries, or use `./electra` for headless analysis. See the [platform verification record](docs/PROGRESS.md) for test coverage.

## Simulate a voltage divider

In the desktop app, select **Run** to solve the preloaded divider, then enter `verify v(out) 2.37 2.63` to check its tolerance bounds. The CLI can run the same analyses from the extracted archive.

```sh
./electra dc examples/divider.cir --trace 'v(out)'
./electra verify examples/divider.cir 'v(out)' 2.37 2.63
./electra tran examples/rc-step.cir 10u 5m --trace 'v(out)' --format html --output rc-report.html
```

The nominal divider produces 2.5 V. If each resistor varies independently by ±5%, the theoretical output spans 2.375–2.625 V. Electra encloses those bounds with outward rounding for the supported divider topology. Monte Carlo samples and enumerated corners report the values they evaluate. A sample set within the requested bounds still yields an indeterminate whole-range verdict.

## Analysis and verification

| Workflow | Supported methods |
| --- | --- |
| Simulate | DC operating point and source sweep, complex AC, and Backward Euler transient |
| Diagnose | Missing ground, disconnected or floating nodes, conflicting or redundant sources, and singular systems |
| Check tolerances | Seeded Monte Carlo, bounded corner enumeration, local DC sensitivity, and a certified interval for the supported divider |
| Save and share | Local projects, CSV or JSON data, and self-contained HTML plots |

## Build and explore the engine

Use the pinned Rust 1.91.1 toolchain and a native linker. A Windows build uses MSVC and the Windows SDK. Linux desktop builds link against GTK 3 and its system libraries.

```sh
cargo build --locked --release
cargo build --locked --release --no-default-features --bin electra
```

The second command builds the CLI without the desktop feature. [`crates/core/`](crates/core) contains parsing, modified nodal analysis, diagnostics, and tolerance methods. [`src/desktop/`](src/desktop) handles the editor and plots, and [`src/report.rs`](src/report.rs) formats exports.

- **Using Electra** · [Desktop and CLI guide](docs/USER_GUIDE.md) · [Netlist reference](docs/NETLIST.md) · [Exercises](docs/EXERCISES.md)
- **How it works** · [Architecture](docs/ARCHITECTURE.md) · [Mathematics](docs/MATHEMATICS.md) · [Algorithms](docs/ALGORITHMS.md)
- **Evidence and boundaries** · [Validation](docs/VALIDATION.md) · [Benchmarks](docs/BENCHMARKS.md) · [Limitations](docs/LIMITATIONS.md) · [Security](docs/SECURITY.md) · [Release process](docs/RELEASING.md)

[MIT license](LICENSE) · [Third-party notices](THIRD_PARTY_NOTICES.md)
