# Progress

## 0.1.0 engineering handoff

The initial workspace contained no project files and had an empty read-only `.git` mount. The implementation and GitHub Actions workflow are ready to import into Git. No code was pushed or published.

### Completed

1. Bounded SPICE-like parsing, independent Rust MNA, DC operating point, DC sweep and diagnostics.
2. RLC stamps, complex AC response and fixed-step Backward Euler with a shortened endpoint interval.
3. Reproducible Monte Carlo, endpoint corners, local sensitivity and three-state DC constraint verification. Whole-interval certification covers the recognized unloaded resistor divider.
4. Linux GTK 3 and Windows Win32 desktop implementations, background analysis and export, cancellation, projects, plots, and CSV, JSON and standalone HTML reports.
5. Native Linux release build and native GUI workflow, locked Windows GNU cross-build, portable packaging, checksums, examples, documentation, and native-platform GitHub Actions.

### Verification

- Rust formatting, strict Clippy and Linux release builds. The debug and release test suites each run 22 substantive tests, including 512 generated divider cases inside one property test.
- The 5 V divider gives 2.5 V. Corners give 2.375 and 2.625 V within 1e-12 V. The directed enclosure is within 1e-13 V of the analytical bounds.
- RC/RL transients match the Backward Euler recurrence and converge toward the continuous solution within the documented timestep budget. RLC complex AC values match closed-form references. Invalid and singular circuits fail safely. Same-seed Monte Carlo is reproducible.
- The Linux GUI passed transient, AC, diagnosis, save, reopen through the file chooser and launch path, export, and cancellation workflows under Xvfb on the Linux host. The exported trace values were compared against the discrete analytical RC response.
- Windows x64 release binaries were cross-built with Rust 1.91.1, MinGW GCC 14.2 and a static compiler runtime setting. PE inspection found console and graphical subsystems and Windows platform DLL imports. Windows unit and integration test executables also linked in cross-build mode. The native Windows CI workflow is configured and has no run result in this workspace.
- See [BENCHMARKS.md](BENCHMARKS.md) for measured resource targets. The optional ngspice reference was unavailable. The verified numerical references were analytical.

### Remaining release verification

Run the ZIP's binaries on Windows 11 x64, including a 4 GB dual-core system. Verify cold launch, opening, saving and exporting Unicode paths, and CRT/DLL availability with no development tools installed. Repeat on Windows 10 where feasible. Collect native Windows resource data and HDD cold-start measurements. The Linux binaries use glibc 2.35 or later and the GUI also needs GTK 3, ATK and Cairo system libraries. Broader distribution coverage has not been measured. Code signing and publication require separate authorization.
