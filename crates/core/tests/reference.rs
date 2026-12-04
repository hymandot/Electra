use electra_core::{
    Analysis, Circuit, Complex, Control, DiagnosticCode, Error, Evidence, Interval, Limits,
    Measurement, Scale, ToleranceMethod, Verdict, diagnose, read_number, simulate, verify,
};
use std::f64::consts::TAU;

const DIVIDER: &str = include_str!("../../../examples/divider.cir");
const RC: &str = include_str!("../../../examples/rc-step.cir");
const RL: &str = include_str!("../../../examples/rl-step.cir");
const RLC: &str = include_str!("../../../examples/rlc-bandpass.cir");

fn near(actual: f64, expected: f64, absolute: f64, relative: f64) {
    let error = (actual - expected).abs();
    assert!(
        error <= absolute + relative * expected.abs(),
        "actual {actual:e}, expected {expected:e}, absolute error {error:e}"
    );
}

fn reference(actual: f64, expected: f64) {
    near(actual, expected, 1e-8, 1e-6);
}

fn solve(netlist: &str, analysis: Analysis, traces: &[&str]) -> electra_core::ResultSet {
    simulate(
        &Circuit::parse(netlist).unwrap(),
        &analysis,
        traces,
        Limits::default(),
        &Control::default(),
    )
    .unwrap()
}

fn verify_divider(method: ToleranceMethod, low: f64, high: f64) -> electra_core::Verification {
    verify(
        &Circuit::parse(DIVIDER).unwrap(),
        Measurement {
            trace: "V(Out)".into(),
            allowed: Interval { low, high },
        },
        method,
        Limits::default(),
        &Control::default(),
    )
    .unwrap()
}

#[test]
fn divider_analytical_operating_point() {
    let result = solve(DIVIDER, Analysis::Dc, &["v(out)", "i(v1)", "v(gnd)"]);
    reference(result.traces[0].values[0].re, 2.5);
    reference(result.traces[1].values[0].re, -0.00025);
    assert_eq!(result.traces[2].values[0], Complex::ZERO);
}

#[test]
fn current_direction_and_reversed_sweep() {
    let circuit = "I1 0 n 2m\nR1 n GND 1k\n";
    let result = solve(
        circuit,
        Analysis::Sweep {
            source: "I1".into(),
            start: 2e-3,
            stop: -2e-3,
            points: 5,
        },
        &["v(n)"],
    );
    assert_eq!(result.axis_unit, "A");
    for (&axis, voltage) in result.axis.iter().zip(&result.traces[0].values) {
        reference(voltage.re, axis * 1000.0);
    }
}

#[test]
fn opposing_sources_and_series_currents() {
    let result = solve(
        "V1 a 0 4\nV2 b a -2\nR1 b 0 2k\nL1 b c 1m\nR2 c 0 2k\nC1 c a 2u",
        Analysis::Dc,
        &["v(b)", "v(c)", "i(v1)", "i(v2)", "i(l1)"],
    );
    for (trace, expected) in result.traces.iter().zip([2.0, 2.0, -0.002, -0.002, 0.001]) {
        reference(trace.values[0].re, expected);
    }
}

#[test]
fn rc_and_rl_match_backward_euler_and_converge() {
    for (netlist, trace, steady) in [(RC, "v(out)", 1.0), (RL, "i(l1)", 0.1)] {
        let mut previous_error = f64::INFINITY;
        for step in [2e-5, 1e-5, 5e-6] {
            let response = solve(netlist, Analysis::Transient { step, stop: 0.003 }, &[trace]);
            assert_eq!(response.traces[0].values[0].re, 0.0);
            let mut max_error: f64 = 0.0;
            let tau = 0.001;
            for (index, (&time, value)) in response
                .axis
                .iter()
                .zip(&response.traces[0].values)
                .enumerate()
            {
                let exact = steady * (-(-time / tau).exp_m1());
                let discrete = steady * (1.0 - (1.0 + step / tau).powf(-(index as f64)));
                near(value.re, discrete, 5e-12, 1e-10);
                near(value.re, exact, 1e-12 + steady * 0.3 * step / tau, 0.0);
                max_error = max_error.max((value.re - exact).abs());
            }
            assert!(max_error < 0.52 * previous_error);
            previous_error = max_error;
        }
    }
}

#[test]
fn shortened_last_step_and_delayed_current_step() {
    let result = solve(
        "I1 0 n DC 0 STEP 1.5m 1m\nR1 n 0 1k\nC1 n 0 1u",
        Analysis::Transient {
            step: 0.001,
            stop: 0.0025,
        },
        &["v(n)"],
    );
    assert_eq!(result.axis, vec![0.0, 0.001, 0.002, 0.0025]);
    let values = &result.traces[0].values;
    reference(values[1].re, 0.0);
    reference(values[2].re, 0.5);
    reference(values[3].re, 2.0 / 3.0);
    let short = solve(
        RC,
        Analysis::Transient {
            step: 2e-3,
            stop: 1e-3,
        },
        &["v(out)"],
    );
    assert_eq!(short.axis, vec![0.0, 0.001]);
    reference(short.traces[0].values[1].re, 0.5);
}

#[test]
fn rlc_frequency_response_complex_reference() {
    for scale in [Scale::Log, Scale::Linear] {
        let result = solve(
            RLC,
            Analysis::Ac {
                start: 10.0,
                stop: 1e5,
                points: 401,
                scale,
            },
            &["v(out)"],
        );
        assert_eq!(result.axis[0], 10.0);
        assert_eq!(result.axis[400], 1e5);
        for (&frequency, value) in result.axis.iter().zip(&result.traces[0].values) {
            let omega = TAU * frequency;
            let x = omega * 0.01 - (omega * 1e-6).recip();
            let divisor = 400.0 + x * x;
            reference(value.re, 400.0 / divisor);
            reference(value.im, -20.0 * x / divisor);
        }
    }
    let resonance = (0.01_f64 * 1e-6).sqrt().recip() / TAU;
    let result = solve(
        RLC,
        Analysis::Ac {
            start: resonance,
            stop: resonance,
            points: 1,
            scale: Scale::Log,
        },
        &["v(out)"],
    );
    reference(result.traces[0].values[0].magnitude(), 1.0);
    reference(result.traces[0].values[0].phase_degrees(), 0.0);
}

#[test]
fn ac_current_source_phase_and_open_dc_capacitor() {
    let circuit = "I1 0 out AC 2m 90\nR1 out 0 1k\nC1 out 0 1u";
    let frequency = 1000.0 / TAU;
    let result = solve(
        circuit,
        Analysis::Ac {
            start: frequency,
            stop: frequency,
            points: 1,
            scale: Scale::Linear,
        },
        &["v(out)"],
    );
    reference(result.traces[0].values[0].re, 1.0);
    reference(result.traces[0].values[0].im, 1.0);
    reference(
        solve(circuit, Analysis::Dc, &["v(out)"]).traces[0].values[0].re,
        0.0,
    );
}

#[test]
fn ac_capacitive_reference_can_be_usable_without_a_dc_path() {
    let netlist = "I1 0 out AC 1m 0\nC1 out 0 1u";
    let frequency = 1000.0 / TAU;
    let result = solve(
        netlist,
        Analysis::Ac {
            start: frequency,
            stop: frequency,
            points: 1,
            scale: Scale::Log,
        },
        &["v(out)"],
    );
    reference(result.traces[0].values[0].re, 0.0);
    reference(result.traces[0].values[0].im, -1.0);
    assert_eq!(
        diagnose(&Circuit::parse(netlist).unwrap())[0].code,
        DiagnosticCode::Floating
    );
}

#[test]
fn diagnostic_topologies_and_singular_pivot() {
    for (text, expected) in [
        ("R1 a b 1k", DiagnosticCode::MissingGround),
        ("V1 in 0 1\nR1 p q 1k", DiagnosticCode::Disconnected),
        ("V1 in 0 1\nC1 in out 1u", DiagnosticCode::Floating),
        (
            "V1 a 0 1\nV2 a b 1\nV3 b 0 2",
            DiagnosticCode::ContradictorySource,
        ),
        ("V1 a 0 1\nV2 0 a -1", DiagnosticCode::RedundantSource),
        ("R1 a b 1\nR2 b 0 1e18\nI1 0 a 1", DiagnosticCode::Singular),
        ("R1 a 0 1e-320\nI1 0 a 1", DiagnosticCode::Numerical),
    ] {
        let circuit = Circuit::parse(text).unwrap();
        let issues = diagnose(&circuit);
        assert!(
            issues.iter().any(|diagnostic| diagnostic.code == expected),
            "{issues:?}"
        );
        assert!(
            simulate(
                &circuit,
                &Analysis::Dc,
                &[],
                Limits::default(),
                &Control::default()
            )
            .is_err()
        );
    }
    assert!(diagnose(&Circuit::parse(DIVIDER).unwrap()).is_empty());
}

#[test]
fn seeded_statistics_and_corner_reference() {
    let method = ToleranceMethod::MonteCarlo {
        samples: 4000,
        seed: 42,
    };
    let first = verify_divider(method, 2.37, 2.63);
    let second = verify_divider(method, 2.37, 2.63);
    assert_eq!(first.verdict, Verdict::Indeterminate);
    assert_eq!(first.evidence, Evidence::UniformSamples);
    let first = first.statistics.unwrap();
    let second = second.statistics.unwrap();
    assert_eq!(
        first.mean.unwrap().to_bits(),
        second.mean.unwrap().to_bits()
    );
    assert_eq!(
        first.sample_deviation.unwrap().to_bits(),
        second.sample_deviation.unwrap().to_bits()
    );
    assert_eq!(first.solved, 4000);
    assert_eq!(first.inside, 4000);
    let different = verify_divider(
        ToleranceMethod::MonteCarlo {
            samples: 4000,
            seed: 43,
        },
        2.37,
        2.63,
    );
    assert_ne!(first.mean, different.statistics.unwrap().mean);
    let corners = verify_divider(ToleranceMethod::Corners, 2.37, 2.63);
    assert_eq!(corners.verdict, Verdict::Indeterminate);
    let corner_stats = corners.statistics.unwrap();
    assert_eq!(corner_stats.attempted, 4);
    assert!(corner_stats.mean.is_none());
    let interval = corner_stats.observed.unwrap();
    near(interval.low, 2.375, 1e-12, 0.0);
    near(interval.high, 2.625, 1e-12, 0.0);
    let violation = verify_divider(ToleranceMethod::Corners, 2.4, 2.6);
    assert_eq!(violation.verdict, Verdict::Fail);
    assert_eq!(violation.witness.unwrap().parameters.len(), 2);
}

#[test]
fn directed_divider_certificate_and_sensitivity() {
    let result = verify_divider(ToleranceMethod::CertifiedDivider, 2.37, 2.63);
    assert_eq!(result.verdict, Verdict::Pass);
    let interval = result.certified.unwrap();
    assert!(interval.low <= 2.375 && interval.high >= 2.625);
    near(interval.low, 2.375, 1e-13, 0.0);
    near(interval.high, 2.625, 1e-13, 0.0);
    assert_eq!(
        verify_divider(ToleranceMethod::CertifiedDivider, 2.4, 2.6).verdict,
        Verdict::Fail
    );
    assert_eq!(
        verify_divider(ToleranceMethod::CertifiedDivider, 2.375, 2.625).verdict,
        Verdict::Indeterminate
    );
    let derivative = verify_divider(ToleranceMethod::Sensitivity, 2.37, 2.63);
    assert_eq!(derivative.verdict, Verdict::Indeterminate);
    for (entry, sign) in derivative.sensitivity.iter().zip([-1.0, 1.0]) {
        near(entry.derivative, sign * 1.25e-4, 1e-11, 1e-6);
        near(entry.elasticity.unwrap(), sign * 0.5, 1e-9, 1e-6);
    }
    let rc = verify(
        &Circuit::parse(RC).unwrap(),
        Measurement {
            trace: "v(out)".into(),
            allowed: Interval {
                low: -1.0,
                high: 1.0,
            },
        },
        ToleranceMethod::CertifiedDivider,
        Limits::default(),
        &Control::default(),
    )
    .unwrap();
    assert_eq!(rc.evidence, Evidence::UnsupportedCertificate);
}

#[test]
fn properties_random_dividers_and_polarity_reversal() {
    let mut seed = 86139701410571017_u64;
    let mut unit = || {
        seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1);
        ((seed >> 32) as u32) as f64 / u32::MAX as f64
    };
    for index in 0..512 {
        let upper = 10_f64.powf(unit() * 10.0 - 3.0);
        let lower = 10_f64.powf(unit() * 10.0 - 3.0);
        let vin = (unit() - 0.5) * 50.0;
        let tu = unit() * 25.0;
        let tl = unit() * 25.0;
        let (source, first, second) = if index % 2 == 0 {
            (format!("V1 in 0 {vin:.17e}"), "in out", "out 0")
        } else {
            (format!("V1 0 in {:.17e}", -vin), "out in", "0 out")
        };
        let netlist = format!(
            "{source}\nR1 {first} {upper:.17e}\nR2 {second} {lower:.17e}\n.tol R1 {tu:.17e}%\n.tol R2 {tl:.17e}%"
        );
        let output = solve(&netlist, Analysis::Dc, &["v(out)"]);
        near(
            output.traces[0].values[0].re,
            vin * lower / (upper + lower),
            1e-11,
            1e-9,
        );
        let circuit = Circuit::parse(&netlist).unwrap();
        let result = verify(
            &circuit,
            Measurement {
                trace: "v(out)".into(),
                allowed: Interval {
                    low: -26.0,
                    high: 26.0,
                },
            },
            ToleranceMethod::CertifiedDivider,
            Limits::default(),
            &Control::default(),
        )
        .unwrap();
        let interval = result.certified.unwrap();
        for position in [0.0, 0.29, 0.61, 1.0] {
            let a = upper * (1.0 + (2.0 * position - 1.0) * tu / 100.0);
            let b = lower * (1.0 - (2.0 * position - 1.0) * tl / 100.0);
            let value = vin * (b / (a + b));
            assert!(
                (interval.low..=interval.high).contains(&value),
                "{interval:?} excludes {value}"
            );
        }
    }
}

#[test]
fn strict_parser_units_and_dialect() {
    let circuit = Circuit::parse("\u{feff}* ignored\r\n.Title Example\r\nV1 IN GND DC +2 AC 1 -90 STEP 0 3\r\nR1 In out 1MEG ; filter\r\n.TOL r1 0%\r\n.END\r\n").unwrap();
    assert_eq!(circuit.title(), "Example");
    assert_eq!(circuit.nodes(), &["0", "in", "out"]);
    for (value, expected) in [
        ("2.5m", 0.0025),
        ("2.5M", 0.0025),
        ("2.5Meg", 2.5e6),
        ("-1e-3k", -1.0),
        ("5p", 5e-12),
    ] {
        near(read_number(value).unwrap(), expected, 0.0, 2e-16);
    }
    for text in ["1kOhm", "inf", "NaN", "1e-320f", "5e400", "1e+", "3%", "1μ"] {
        assert!(read_number(text).is_err(), "{text}");
    }
}

#[test]
fn malformed_inputs_rejected_without_panics() {
    for text in [
        "",
        ".include command",
        ".control\nshell exploit",
        "D1 a 0 model",
        "V1 out 0 pulse(0 1)",
        "V1 out 0 0 AC 1",
        "V1 out 0 AC -1 0",
        "V1 out 0 STEP -1 3",
        "R1 a 0 0",
        "R1 a 0 -1",
        "R1 a 0 2 ext",
        "R1 a 0 1\nr1 b 0 2",
        ".title a\n.title b\nR1 a 0 1",
        "R1 a 0 1\n.end\nR2 a 0 1",
        ".tol R2 5%\nR1 a 0 1",
        ".tol R1 100%\nR1 a 0 1",
        "V1 out 0 1\n.tol V1 5%",
        "R1 a 0 1\0",
        "R1 α 0 1",
        "R1 a 0",
        "R1 a 0 1\n+ x",
    ] {
        assert!(Circuit::parse(text).is_err(), "{text:?}");
    }
    let mut seed = 0xa934b51_u32;
    for count in 0..1024 {
        let mut generated = String::new();
        for _ in 0..count % 120 {
            seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
            generated.push(char::from_u32((seed >> 23) & 0xff).unwrap());
        }
        let _ = Circuit::parse(&generated);
    }
}

#[test]
fn resource_limits_and_cancellation() {
    let circuit = Circuit::parse(RLC).unwrap();
    let control = Control::default();
    for (analysis, limits) in [
        (
            Analysis::Dc,
            Limits {
                max_unknowns: 4,
                ..Limits::default()
            },
        ),
        (
            Analysis::Dc,
            Limits {
                max_work: 1,
                ..Limits::default()
            },
        ),
        (
            Analysis::Dc,
            Limits {
                max_values: 1,
                ..Limits::default()
            },
        ),
        (
            Analysis::Dc,
            Limits {
                max_points: 0,
                ..Limits::default()
            },
        ),
        (
            Analysis::Transient {
                step: 1e-9,
                stop: 1.0,
            },
            Limits::default(),
        ),
        (
            Analysis::Ac {
                start: 1.0,
                stop: 2.0,
                points: 100_002,
                scale: Scale::Log,
            },
            Limits::default(),
        ),
    ] {
        assert!(matches!(
            simulate(&circuit, &analysis, &[], limits, &control),
            Err(Error::Limit(_))
        ));
    }
    let large = "x".repeat(Limits::MAX_INPUT_BYTES + 1);
    assert!(matches!(Circuit::parse(&large), Err(Error::Limit(_))));
    let many = (0..4097)
        .map(|index| format!("R{index} a 0 1\n"))
        .collect::<String>();
    assert!(matches!(Circuit::parse(&many), Err(Error::Limit(_))));
    let more_corners = (1..=13)
        .map(|index| format!("R{index} in 0 1\n.tol R{index} 1%\n"))
        .collect::<String>();
    let circuit = Circuit::parse(&format!("V1 in 0 1\n{more_corners}")).unwrap();
    assert!(matches!(
        verify(
            &circuit,
            Measurement {
                trace: "v(in)".into(),
                allowed: Interval {
                    low: 0.0,
                    high: 2.0
                },
            },
            ToleranceMethod::Corners,
            Limits::default(),
            &control
        ),
        Err(Error::Limit(_))
    ));
    control.clone().cancel();
    assert!(matches!(
        simulate(&circuit, &Analysis::Dc, &[], Limits::default(), &control),
        Err(Error::Cancelled)
    ));
}
