# Benchmarks

Measurements are from the Linux development host on 2026-12-04. It has an Intel Core i5-2410M with two cores and four hardware threads, 7.7 GiB RAM, 3.9 GiB zram swap, and an SSD. The workspace volume had about 41 GiB free before work. Builds used two jobs and Rust 1.91.1. The Linux releases used the default release profile, thin LTO, and symbol stripping.

## Reproduce

```sh
cargo build --locked --release -j 2
python3 scripts/bench.py
xvfb-run -a dbus-run-session -- python3 scripts/gui-smoke.py
```

The benchmark takes `--time-tool` if GNU time is elsewhere. It builds deterministic circuit inputs in a temporary directory, sends CSV or JSON to the null device, and records subprocess peak resident memory, CPU time, and end-to-end wall time. Every run includes process startup and export formatting. GNU time reports CPU time in 10 ms increments. GUI timings use the native accessibility tree and actual file dialogs in an isolated virtual X11 display. GUI process-tree RSS sums observed process resident sets in 10 ms samples. Host display and session services run separately. Measurements are warm-cache observations under regular desktop load.

The CLI probes cover version startup, a divider operating point, a 62-unknown 401-point AC ladder, a 50,001-point RC transient, and an 18-unknown 20,000-trial Monte Carlo ladder. The GUI workflow additionally runs a 100,001-point transient, saves and reloads a project, verifies a JSON export, and measures time from clicking Cancel to seeing the outcome. The suite does not measure Windows, a 4 GB physical computer, a cold disk cache, or HDD startup.

## Linux CLI

| Workload | Median wall | Max wall | Median CPU | Peak RSS | Throughput |
| --- | ---: | ---: | ---: | ---: | ---: |
| Version startup, 25 trials | 2.36 ms | 3.62 ms | <10 ms | 2.54 MiB | — |
| DC divider, 15 trials | 2.37 ms | 2.50 ms | <10 ms | 2.69 MiB | — |
| 62-unknown AC, 5 trials | 68.70 ms | 141.50 ms | 60 ms | 2.93 MiB | 5,837 per s |
| 50,001-point RC transient, 3 trials | 55.70 ms | 67.33 ms | 50 ms | 3.69 MiB | 897,744 per s |
| 20,000-trial Monte Carlo, 5 trials | 322.17 ms | 327.85 ms | 310 ms | 2.59 MiB | 62,078 per s |

## Linux desktop

| Measurement | Observed |
| --- | ---: |
| Accessible ready, median of three launches | 0.205 s |
| Accessible ready, maximum of three launches | 0.803 s |
| Maximum idle RSS at accessible ready | 84.95 MiB |
| Full workflow instance peak RSS | 51.25 MiB |
| Largest sampled GUI process tree | 84.95 MiB across one process |
| Click to a 501-point result | 25.9 ms |
| Cancel click to observed completion | 20.7 ms |

## Acceptance budgets

| Engineering target | Measured status |
| --- | --- |
| CLI below 40 MB | Met in tested Linux CLI workloads |
| Idle GUI below 100 MB | Met in measured Linux startup |
| Typical below 200 MB | Met in tested Linux AC, transient, and GUI workflows |
| Statistical below 400 MB | Met in the Linux Monte Carlo case |
| Peak process tree below 750 MB | Met in observed Linux application runs |
| Archive below 30 MB | Met for both local release archives |
| SSD startup below 2 s | Met in the measured Linux warm-cache runs |
| HDD startup below 5 s | Unmeasured |
| Windows 11 with 4 GB RAM | Unmeasured on a native target environment |

Stripped executable sizes in bytes were 632,936 for Linux CLI, 733,664 for Linux GUI, 563,200 for Windows CLI, and 668,672 for Windows GUI. The Windows sizes are from a cross-build.
