# Electra

Electra is an offline circuit simulator for linear RLC networks. The Rust engine runs independently of SPICE, the native editor, and the reporting tools. The desktop and command line accept the same netlists and project files.

- Simulate DC operating points, source sweeps, complex AC response and Backward Euler transients.
- Diagnose missing ground, disconnected and floating nodes, contradictory or redundant ideal sources, and singular systems.
- Run seeded Monte Carlo experiments, enumerate tolerance corners, and compute local DC sensitivities.
- Verify voltage constraints with a rigorous enclosure for the supported resistor-divider topology.
- Save projects locally and export CSV, JSON, or standalone HTML with plots.

## Install

Download a platform archive from the [GitHub releases](https://github.com/hymandot/Electra/releases/latest).

Extract the archive for your platform and keep the included examples and notices. No installer is needed. On Linux, launch `./electra-gui` from the extracted directory or invoke `./electra` in a terminal. The Linux GUI uses the distribution's GTK 3 shared libraries. The CLI uses the platform's glibc and does not require the desktop stack. On Windows, launch `electra-gui.exe` or run `.\electra.exe` from PowerShell. See the [verification record](docs/PROGRESS.md) for platform test status.

## Quick start

```text
./electra dc examples/divider.cir --trace 'v(out)'
./electra tran examples/rc-step.cir 10u 5m --trace 'v(out)' --format html --output rc-report.html
./electra ac examples/rlc-bandpass.cir 100 100k 201 log --trace 'v(out)'
./electra verify examples/divider.cir 'v(out)' 2.37 2.63
./electra mc examples/divider.cir 'v(out)' 2.37 2.63 10000 42
```

The nominal divider produces **2.5 V**. Its ideal independent ±5% resistor tolerances give analytical bounds of **2.375–2.625 V**. Certification encloses the bounds with outward rounding. Monte Carlo and corner outputs describe evaluations at specific component values. An all-in-range sample set gives an indeterminate whole-range verdict.

The desktop opens with the divider example. Select **Run** for the operating point, or enter `verify v(out) 2.37 2.63` for the interval check. Open [`examples/rc-step.cir`](examples/rc-step.cir) and run `tran 10u 5m --trace v(out)` to plot the capacitor response. Use **Save project** to keep the netlist and command together, and **Export** to save an offline report.

## Build from source

Rust 1.91.1, Rustfmt, Clippy, and a native linker are needed for development. The Linux desktop build links against GTK 3, GDK, GLib, GObject, ATK, and Cairo sonames. Windows native builds use the MSVC Rust target and Windows SDK. The first dependency fetch for Windows needs a crate cache or network access.

```sh
cargo build --locked --release
```

Use `cargo build --locked --release --no-default-features --bin electra` for a headless build.

## Architecture and project files

[`crates/core/`](crates/core) parses netlists, stamps modified nodal analysis systems, solves them, and evaluates tolerance bounds. [`src/main.rs`](src/main.rs) provides the CLI, [`src/desktop/`](src/desktop) handles the native interface, and [`src/report.rs`](src/report.rs) formats exports. Both entry points use the same Rust engine. See the [netlist reference](docs/NETLIST.md) for supported elements, suffixes, and analysis options.

## Documentation

[User guide](docs/USER_GUIDE.md) · [Netlist syntax](docs/NETLIST.md) · [Architecture](docs/ARCHITECTURE.md) · [Mathematics](docs/MATHEMATICS.md) · [Algorithms](docs/ALGORITHMS.md) · [Validation](docs/VALIDATION.md) · [Benchmarks](docs/BENCHMARKS.md) · [Security](docs/SECURITY.md) · [Limitations](docs/LIMITATIONS.md) · [Exercises](docs/EXERCISES.md) · [Release preparation](docs/RELEASING.md) · [Progress](docs/PROGRESS.md)

[MIT license](LICENSE) · [Third-party notices](THIRD_PARTY_NOTICES.md)
