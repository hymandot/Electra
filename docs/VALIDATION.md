# Validation

| Reference | Expected result | Automated coverage |
| --- | --- | --- |
| Equal 10 kΩ divider at 5 V | 2.5 V and −0.25 mA source branch current | Analytical DC, pivoting, CLI and seeded property checks |
| Independent ±5% divider | 2.375–2.625 V analytical bounds | Directed enclosure, observed corners, reversed polarity, pass/fail/indeterminate |
| RC and RL step | Continuous and discrete analytical responses | Three timesteps, convergence, delayed current step, shortened final step |
| Series RLC response | Complex closed-form transfer | 401-point linear and logarithmic grids plus resonance |
| Diagnostics | Explicit error for topology and numeric faults | Missing ground, disconnected and floating nodes, source loops, singular pivot, nonfinite stamp |
| AC source polarity and phase | Positive and quadrature voltages for test sources | Complex current-source calculation and capacitive reference |
| Seeded trials | Identical values for the same seed and build | Bitwise sample statistic checks and CLI byte-for-byte comparison |
| Imported files and bounds | Controlled failures | Generated malformed input, unsupported syntax, caps, cancellation and safe exports |
| Desktop workflows | Shared project and result formats | Native GTK smoke with accessible controls and JSON verification |

Reference tests use `|actual − expected| ≤ 1e-8 + 1e-6 |expected|` unless a case exercises a tighter check. RC and RL tests compare continuous values with `1e-12 + 0.3 × steady_state × h/τ` for the tested timestep range from 5 µs to 20 µs and a 1 ms time constant. They also compare directly with the Backward Euler recurrence at `5e-12 + 1e-10 |expected|`. The maximum continuous error drops by more than 48% after each halving. The 512 parameterized divider trials cover a ten-decade resistor range, reverse component orientations, exercise negative inputs, and check interval enclosure of representative interior values.

```sh
cargo test --locked --workspace --all-features
cargo test --locked --release --workspace --all-features
xvfb-run -a dbus-run-session -- python3 scripts/gui-smoke.py
```

The GUI test needs GTK 3, PyGObject, AT-SPI, xdotool and an isolated X11 display. CI runs it with Xvfb on Linux. Native Windows CI runs the release CLI and Windows tests. The local Windows release cross-build can be checked for PE architecture, subsystem, and required DLLs. See [PROGRESS.md](PROGRESS.md) for tests actually run.
