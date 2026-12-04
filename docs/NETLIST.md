# Netlist dialect

Use UTF-8 text with one statement per line. A leading UTF-8 BOM, LF, and CRLF are accepted. Blank lines and lines beginning with `*` after indentation are ignored. A semicolon starts an inline comment. Nodes and identifiers are case insensitive. They contain 1–64 ASCII letters, digits, underscores, or hyphens. Ground is `0` or `gnd`.

## Elements

| Syntax | Interpretation |
| --- | --- |
| `Rname positive negative resistance` | Linear resistance in ohms |
| `Lname positive negative inductance` | Linear inductance in henries |
| `Cname positive negative capacitance` | Linear capacitance in farads |
| `Vname positive negative source` | Ideal independent voltage source in volts |
| `Iname positive negative source` | Ideal independent current source in amperes |

Passive values must be finite and positive. Element names must be unique. Current is positive when it flows from the positive terminal to the negative terminal. An independent voltage source imposes the specified positive-minus-negative voltage. Trace names use `v(node)` for a voltage to ground and `i(element)` for a voltage-source or inductor branch current.

A source accepts an optional bare DC number or explicit `DC value`, an optional `AC magnitude phase_degrees`, and an optional `STEP time_seconds after_value`. Each clause can occur once. Explicit clauses can appear in any order. The bare DC form can appear only first. An unspecified DC value and AC magnitude default to zero. A step switches the pre-step DC value to the specified after value at the first positive output time on or after the configured step time. A transient first records the pre-step DC equilibrium at time zero.

```text
.title RC low-pass with a 1 V step
V1 in 0 DC 0 AC 1 0 STEP 0 1
R1 in out 1k
C1 out 0 1u
.tol R1 5%
.end
```

## Values and directives

Numbers are decimal or scientific notation with at most one optional engineering suffix. Suffixes are case insensitive.

| Suffix | Multiplier |
| --- | ---: |
| `t` | 1e12 |
| `g` | 1e9 |
| `meg` | 1e6 |
| `k` | 1e3 |
| `m` | 1e-3 |
| `u` | 1e-6 |
| `n` | 1e-9 |
| `p` | 1e-12 |
| `f` | 1e-15 |

`.title text` optionally sets the display title once. The first line is parsed as a circuit statement unless it is blank, a comment, or a supported directive. `.tol element percentage%` associates an independent symmetric tolerance in `[0%, 100%)` with an R, L or C element. It may precede the element. `.end` optionally ends the netlist. Only blank and comment lines may follow it.

Analysis is selected through the CLI or desktop. SPICE analysis directives such as `.op`, `.ac`, `.tran`, and `.dc` are rejected. The parser also rejects includes, model cards, subcircuits, continuation lines, controlled sources, nonlinear devices, arbitrary functions, unit suffixes such as `kOhm`, and executable directives.
