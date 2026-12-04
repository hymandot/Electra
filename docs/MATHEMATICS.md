# Mathematics

Electra uses modified nodal analysis. Let `a` denote the oriented vector with +1 at the positive terminal and −1 at the negative terminal. Omit the position for ground. Let `v` denote the node voltages and `i` the ideal-source and inductor branch currents.

An admittance `Y` adds `Y a aᵀ` to the nodal block. A known current `I` adds `−a I` to the nodal right-hand side. A branch current adds `a i` to the KCL rows. Its constitutive row is `aᵀ v − Z i = E`.

| Component | DC | AC with angular frequency ω | Backward Euler with step h |
| --- | --- | --- | --- |
| Resistor | `Y = 1/R` | `Y = 1/R` | `Y = 1/R` |
| Capacitor | Open circuit | `Y = j ω C` | `Y = C/h`, with history injection `+a (C/h) aᵀ v_previous` |
| Inductor | `Z = 0` | `Z = j ω L` | `Z = L/h`, with branch right-hand side `−(L/h) i_previous` |
| Voltage source | `Z = 0, E = V_dc` | `Z = 0, E = V_ac` | `Z = 0, E = V(t)` |

Backward Euler samples excitations at the right endpoint and is first-order in timestep for smooth responses. Electra stores the pre-step DC equilibrium at time zero. For RC charge or RL current with initial value zero and a step at zero, the continuous normalized response is `1 − exp(−t/τ)` and the equal-step discrete response is `1 − (1 + h/τ)^−k` after k steps. The transfer across the series RLC resistor is `R / [R + j(ωL − 1/(ωC))]`.

## Certified resistor divider

For a fixed-voltage input, positive series resistors `R_top` and `R_bottom`, and no load other than the bottom resistor, the output is `V_in R_bottom / (R_top + R_bottom)`. For positive input, this is strictly decreasing in `R_top` and increasing in `R_bottom`. For negative input the signs reverse. Independent tolerances therefore put both extrema at known opposite endpoints. At 5 V with 10 kΩ nominal resistances and decimal ±5% tolerance, the exact analytical endpoints are 2.375 V and 2.625 V.

The implemented certificate considers the parsed binary64 quantities as exact parameters of its real-valued model. It encloses the arithmetic for both endpoint values by expanding each rounded operation with adjacent representable numbers, and reverses the endpoints for negative input. The outer bounds enclose the entire continuous rectangle. The opposite endpoint enclosure edges can certify an actual violation. An enclosure that overlaps a constraint boundary may produce indeterminate, even for decimal values that appear equal. This reasoning is implemented for the recognized three-component divider topology only.
