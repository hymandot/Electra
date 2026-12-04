# Exercises

## Divider and tolerance

Run the nominal divider and check the sign of `i(v1)`. The source supplies a 0.25 mA load and the reported source branch current is −0.25 mA with the positive-to-negative convention. Run `corners` and find the resistor pair for 2.625 V. Compare `verify` at 2.37 to 2.63 V with the same test using only Monte Carlo, then tighten the constraint to 2.4 to 2.6 V.

## Time constant

Run `tran 10u 5m --trace v(out)` on `examples/rc-step.cir`. The output is about 0.63 V at one 1 ms time constant. Halve the step and compare the numerical point against `1 − exp(−1)`. Repeat with `examples/rl-step.cir`, plotting `i(l1)` and comparing against `0.1 × [1 − exp(−1)]` A at one time constant.

## Band-pass response

Run `ac 100 100k 401 log --trace v(out)` on `examples/rlc-bandpass.cir`. Predict the center frequency from `1/(2π√(LC))`, about 1.592 kHz. Set both AC endpoints to that frequency and request one point. Near resonance the transfer magnitude approaches one and phase approaches zero.

## Fault isolation

Copy the divider netlist. Insert another ideal source `V2 in 0 4` and run `diagnose`. Change it to 5 V and compare the redundant-source diagnostic. Remove both sources and move both terminals of `R1` to new nodes that appear nowhere else. Inspect the topology findings before restoring the working circuit.

## Current-loop burden

Run `sweep iloop 4m 20m 17 --trace v(sense)` on `examples/current-sweep.cir`. The 250 Ω burden maps 4–20 mA to 1–5 V. Use `corners v(sense) 2.98 3.02` at nominal 12 mA and check the numerical tolerance witness. Then run `diagnose` on `examples/floating-capacitor.cir` and add a 1 MΩ return path from `out` to ground. Compare the DC diagnostics and the AC response before and after the edit.
