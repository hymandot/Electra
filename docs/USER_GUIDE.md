# User guide

## Desktop

Open text netlists or versioned `.electra` projects. The left pane edits the netlist. The command field takes the same command and arguments as the CLI with the input path removed. Export flags belong to the CLI. The desktop chooses the export format from the filename. A run uses a snapshot of the editor and command. Use **Cancel** to interrupt ongoing solver work.

The results pane shows trace endpoints, diagnostics, or verification evidence. Select the previous or next trace when a calculation returns several signals. The AC plot can switch between magnitude and phase in degrees. Project files store the netlist and command. Reopen a project and run it to regenerate the results. Save CSV or JSON when you need the full output.

## Command line

The input path follows the command. Quote trace names and paths containing spaces as required by the shell. The desktop command uses plain trace names such as `v(out)` without shell quotes.

| Command | Remaining arguments |
| --- | --- |
| `dc INPUT` | Optional export options and trace selection |
| `sweep INPUT` | `SOURCE START STOP POINTS` |
| `ac INPUT` | `START_HZ STOP_HZ POINTS [log\|linear]` |
| `tran INPUT` | `STEP_SECONDS STOP_SECONDS` |
| `diagnose INPUT` | Optional export options |
| `verify INPUT` | `TRACE LOWER UPPER` |
| `mc INPUT` | `TRACE LOWER UPPER SAMPLES SEED` |
| `corners INPUT` | `TRACE LOWER UPPER` |
| `sensitivity INPUT` | `TRACE LOWER UPPER` |
| `project-save INPUT PROJECT` | Optional command and its arguments, without input path |
| `project-run PROJECT` | Optional export options |

Repeat `--trace 'v(out)'` to select columns and reduce memory. The default is all non-ground node voltages and available branch currents. A one-point sweep or AC request requires equal endpoints. A DC sweep can descend. AC defaults to logarithmic spacing. Transient starts with a DC operating point and shortens the final step when required.

Select `--format csv|json|html` and optionally `--output PATH`. Simulation defaults to CSV. Diagnostics and verification default to JSON. Without an output path the report goes to standard output. The CLI preserves existing files, and the desktop confirms overwriting before saving or exporting. Deeply nested paths and file permissions follow operating-system rules.

```text
electra project-save examples/rc-step.cir rc.electra tran 10u 5m --trace 'v(out)'
electra project-run rc.electra --output rc.csv
electra corners examples/divider.cir 'v(out)' 2.4 2.6
electra sensitivity examples/divider.cir 'v(out)' 2.37 2.63
```

## Reports and exit codes

AC reports carry real part, imaginary part, magnitude, and phase degrees. CSV column units are determined by the axis and trace type. JSON includes explicit units. HTML presents a local, script-free summary and up to eight charts. Verification output includes a result, evidence type, nominal value, and method-specific data. Seed values are decimal strings in JSON to preserve all 64 bits. Use CSV or JSON to inspect every row.

| Exit | Meaning |
| ---: | --- |
| 0 | Completed analysis, clean diagnosis, saved project, or verified pass |
| 2 | Invalid input, resource limit, simulation error or I/O error |
| 3 | Findings in `diagnose`, or a failed verification constraint |
| 4 | Completed verification with an indeterminate whole-range outcome |

A result is written before a findings, fail, or indeterminate exit. Automation should preserve the report for exits 3 and 4.
