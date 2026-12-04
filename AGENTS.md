# Electra engineering requirements

Build and maintain a usable, production-oriented, lightweight, offline-first circuit simulation, diagnostics, tolerance analysis, and verification application.

## Development

- Work in the current Linux workspace or Codex Cloud. Inspect existing files, CPU, RAM, swap, storage, and available tools before substantial work. Adapt build parallelism to the environment.
- Preserve user files. Avoid privileged, destructive, and unrelated operations. Never push, publish, or create a release remotely without explicit authorization.
- Build a verified vertical slice before expansion. The implementation sequence is DC and diagnostics, AC and transient, tolerance and verification, native workflows, then optimization and release.
- Write absolutely no first-party source comments, doc comments, or docstrings, including in tests, scripts, and workflow code. Keep mathematical and architectural explanations in separate English Markdown documents.
- Favor explicit types, modular architecture, clear identifiers, and working integrations. Avoid placeholders, unfinished markers, disconnected features, fabricated results, or simulated functionality.
- Keep the simulation engine independently callable and implemented in Rust. Avoid SPICE wrappers, Electron, heavyweight runtimes, embedded browsers, servers, AI models, microservices, and unnecessary dependencies. Select stable dependencies by compatibility, footprint, performance, and license.

## Electrical and numerical behavior

- Support an explicitly documented linear RLC netlist dialect and independent voltage/current sources. Reject unsupported elements and directives.
- Keep MNA stamping, pivoted solving, residual verification, and numerical failures explicit. Support DC operating point, DC sweep, complex AC, and Backward Euler transient.
- Diagnose missing ground, disconnected circuits, floating voltages, contradictory sources, and singular systems.
- Use bounded and seeded Monte Carlo, bounded corner enumeration, and sensitivity analysis. Distinguish sampled or local evidence from mathematical certification. Support pass, fail, and indeterminate verification outcomes.
- Preserve local projects, plotting, CSV and JSON exports, offline HTML reports, native desktop and headless workflows.
- Treat imported data as untrusted. Never execute embedded commands or scripts. Bound workload and allocations, stream statistics and exports, load data lazily where it matters, allow cooperative cancellation, and keep desktop computation off the UI thread.
- Default to a pivoted dense solver for at most 256 unknowns. Introduce sparse solving only when profiling justifies it.

## Validation and release

- Maintain unit, integration, end-to-end, regression, property-based, numerical, malformed-input, and resource-limit coverage. Validate against analytic answers and optionally an independent reference such as ngspice.
- Preserve regression checks for the 5 V equal 10 kΩ divider at 2.5 V and independent ±5% resistor bounds of 2.375–2.625 V. Validate RC and RL transients, RLC AC, safe invalid/singular rejection, and seeded reproducibility.
- Use 1e-8 absolute and 1e-6 relative tolerances for appropriate DC and AC reference problems. Document and test separate timestep-dependent transient tolerances.
- Run formatting, strict linting, compilation, tests, release builds, and end-to-end flows. Report empirical CPU, memory, startup, throughput, responsiveness, and binary size. Investigate failures and record remaining blockers.
- Target 4 GB dual-core Windows 11 x64 computers, with Linux secondary and Windows 10 where feasible. Require CPU only and portable end-user launches. Prefer no manually installed runtime for end users.
- Treat memory targets as unverified until measured. The targets are <40 MB CLI, <100 MB idle GUI, <200 MB typical and <400 MB statistical workload, <750 MB process tree, <30 MB portable archive, <2 s on SSD, and <5 s on HDD.
- Maintain MIT and third-party notices, Cargo.lock, native Windows/Linux GitHub Actions, portable Windows x64 ZIP and Linux executables, examples and exercises, and English documentation.
- Never infer Windows compatibility from a Linux build or cross-compilation. Validate actual Windows executables and 4 GB hardware when available. Record results, platform status, limitations and next work in docs/PROGRESS.md.
