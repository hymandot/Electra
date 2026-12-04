# Architecture

`crates/core` is the independent Rust engine. Its public API accepts UTF-8 netlists, typed analysis requests, result selections, workload limits, and a shared cancellation handle. The core owns no filesystem, UI, network, or process APIs.

| Module | Responsibility |
| --- | --- |
| `model` | Bounded parser, typed components, index assignment, and workload limits |
| `diagnostic` | Physical connectivity, analysis-specific references, and ideal voltage loop checks |
| `numeric` | Complex arithmetic, equilibrated pivoted LU, triangular solves, and residual checks |
| `analysis` | MNA stamping, analysis plan, factor reuse, bounded trace capture |
| `tolerance` | Parameter evaluation, streaming statistics, sensitivity, and divider certificate |

The application library runs both frontends. It serializes projects, handles bounded regular-file import, and writes reports to a buffered stream. Projects store a versioned header, an analysis command, and the original netlist. The command is parsed with an allowlist and never passed to a shell.

The CLI is a single-process synchronous frontend. The Linux desktop uses GTK 3 and Cairo. The Windows desktop uses Win32 controls and CPU-based GDI. Both use a shared session to run one background analysis and one export at a time. The UI polls job completion at 50 ms intervals. Cancellation is checked between points and at LU pivots. A plot traverses the selected trace and retains local minima and maxima in a pixel-scale point budget.

Voltages and branch currents share a compact indexed vector. Trace storage is column-oriented and bounded before allocation. JSON and CSV format one value at a time. The desktop retains only the current result plus any immutable result snapshot in an export in progress. Monte Carlo does not retain every trial.

Linux uses system desktop libraries and no third-party Rust crates. Windows uses the pinned `windows-sys` declarations for its GUI. The Windows release build uses an OS-hosted CI matrix leg. The local GNU cross-build and the CI MSVC build are separate artifacts.
