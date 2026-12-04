# Algorithms

## Graph diagnostics

A physical connectivity pass finds islands in all component edges. A second traversal excludes current sources and, in DC, capacitors. It identifies voltages without a ground-referenced conductive path. A potential-labeled traversal checks loops formed by ideal voltage sources and, in DC, ideal inductors. Inconsistent potentials identify contradictory sources. Consistent loops leave ideal branch currents underdetermined and are diagnosed separately. A numerical solve is attempted on structurally plausible networks.

## Factor and solve

Each MNA row is divided by its maximum coefficient norm, then each column is equilibrated in the same way. LU uses partial row pivoting on the scaled matrix. A pivot of at most `16 n ε` in the maximum-component complex norm is rejected. Triangular solves apply the stored row permutation and recover original column units after back substitution. The original matrix verifies each residual row with a tolerance of `1e-10 (|b_i| + Σ |A_ij x_j|) + MIN_POSITIVE` using the same complex norm. Nonfinite stamps, factors, right-hand sides, solution values, and residual calculations are rejected. A small backward residual is not a bound on forward error for ill-conditioned systems.

DC sweep reuses one LU factorization. AC refactors by frequency. Transient refactors the DC starting point, the regular timestep matrix, and the shortened final timestep matrix when required. For n unknowns, dense factorization costs O(n³), and dense triangular solves and checks cost O(n²). Operating modes use the same complex representation, including real-valued analyses.

## Tolerances and verification

Monte Carlo uses SplitMix64 and a 53-bit mapping to a uniform variate. Every declared passive tolerance is sampled independently. Statistics use streaming Welford updates. The report includes completed trials, successful solves, in-range solves, observed extrema, mean and sample standard deviation when representable. Treat the observed in-range fraction among solved trials as empirical. Trial failures are visible in the attempted-to-solved gap. Failed trials are not imputed.

Corner enumeration visits the 2ᵏ endpoint combinations for k varying component values. Some functions have extrema in the interior, so enumeration alone cannot prove pass over the continuous region. Sensitivity uses centered perturbations of ±1e-5 of each passive nominal value. Elasticity divides relative output change by relative component change when finite. These are local DC derivatives.

A numerical violation beyond a relative guard of 1e-10 on the output/threshold scale returns fail for Monte Carlo or corner evaluation. The report includes a nominal or sampled witness. That guard filters near-boundary floating-point noise and does not claim forward error certification. A whole-region pass requires the dedicated divider certificate. Sensitivity and unsupported certificates return indeterminate. Certified fail requires an endpoint enclosure separated from the allowed interval.

## Work bounds

Defaults are 256 MNA unknowns, 100,001 output points, 1,000,000 complex trace values, and 150,000,000 estimated dense work units per request. The estimate counts `factorizations × n³/3 + solves × (2n² + 6·components + 1)`. The engine also uses hard ceilings on caller-supplied settings. Input is capped at 256 KiB and 4,096 bytes per line. The parser permits up to 4,096 elements and 4,096 non-ground nodes. Monte Carlo accepts up to 100,000 trials. Corner enumeration covers at most 12 varying parameters. A dense workload can hit the work budget below these individual ceilings.
