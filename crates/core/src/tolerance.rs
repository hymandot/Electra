use crate::{
    Circuit, Complex, Control, Device, Error, Limits,
    analysis::{System, check_topology},
    diagnostic::Topology,
};

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Interval {
    pub low: f64,
    pub high: f64,
}

#[derive(Debug, Clone)]
pub struct Measurement {
    pub trace: String,
    pub allowed: Interval,
}

#[derive(Debug, Clone, Copy)]
pub enum ToleranceMethod {
    MonteCarlo { samples: usize, seed: u64 },
    Corners,
    Sensitivity,
    CertifiedDivider,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verdict {
    Pass,
    Fail,
    Indeterminate,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Evidence {
    UniformSamples,
    EndpointCorners,
    LocalDerivative,
    CertifiedDivider,
    UnsupportedCertificate,
}

#[derive(Debug, Clone)]
pub struct Statistics {
    pub attempted: usize,
    pub solved: usize,
    pub inside: usize,
    pub observed: Option<Interval>,
    pub mean: Option<f64>,
    pub sample_deviation: Option<f64>,
}

#[derive(Debug, Clone)]
pub struct Sensitivity {
    pub component: String,
    pub derivative: f64,
    pub elasticity: Option<f64>,
}

#[derive(Debug, Clone)]
pub struct Witness {
    pub value: f64,
    pub parameters: Vec<(String, f64)>,
}

#[derive(Debug, Clone)]
pub struct Verification {
    pub verdict: Verdict,
    pub evidence: Evidence,
    pub measurement: Measurement,
    pub nominal: f64,
    pub statistics: Option<Statistics>,
    pub certified: Option<Interval>,
    pub sensitivity: Vec<Sensitivity>,
    pub witness: Option<Witness>,
    pub seed: Option<u64>,
}

struct Accumulator {
    solved: usize,
    inside: usize,
    low: f64,
    high: f64,
    mean: f64,
    m2: f64,
}

impl Accumulator {
    fn new() -> Self {
        Self {
            solved: 0,
            inside: 0,
            low: f64::INFINITY,
            high: f64::NEG_INFINITY,
            mean: 0.0,
            m2: 0.0,
        }
    }

    fn observe(&mut self, value: f64, allowed: Interval) {
        self.solved += 1;
        self.inside += usize::from((allowed.low..=allowed.high).contains(&value));
        self.low = self.low.min(value);
        self.high = self.high.max(value);
        let difference = value - self.mean;
        if difference.is_finite() {
            self.mean += difference / self.solved as f64;
        } else {
            let count = self.solved as f64;
            self.mean = (self.mean / count) * (count - 1.0) + value / count;
        }
        self.m2 += difference * (value - self.mean);
    }

    fn finish(self, attempted: usize, evidence: Evidence) -> Statistics {
        let deviation = (self.m2.max(0.0) / self.solved.saturating_sub(1) as f64).sqrt();
        let empirical = evidence == Evidence::UniformSamples;
        Statistics {
            attempted,
            solved: self.solved,
            inside: self.inside,
            observed: (self.solved > 0).then_some(Interval {
                low: self.low,
                high: self.high,
            }),
            mean: (empirical && self.solved > 0 && self.mean.is_finite()).then_some(self.mean),
            sample_deviation: (empirical
                && self.solved > 1
                && self.m2.is_finite()
                && deviation.is_finite())
            .then_some(deviation),
        }
    }
}

struct SplitMix64(u64);

impl SplitMix64 {
    fn unit(&mut self) -> f64 {
        self.0 = self.0.wrapping_add(0x9e3779b97f4a7c15);
        let mut word = self.0;
        word = (word ^ (word >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
        word = (word ^ (word >> 27)).wrapping_mul(0x94d049bb133111eb);
        ((word ^ (word >> 31)) >> 11) as f64 / (1_u64 << 53) as f64
    }
}

pub fn verify(
    circuit: &Circuit,
    measurement: Measurement,
    method: ToleranceMethod,
    limits: Limits,
    control: &Control,
) -> Result<Verification, Error> {
    control.check()?;
    let allowed = measurement.allowed;
    if !allowed.low.is_finite() || !allowed.high.is_finite() || allowed.low > allowed.high {
        return Err(Error::Input(
            "constraint limits must be finite and ordered".into(),
        ));
    }
    let system = System::new(circuit, limits)?;
    let column = system.column(&measurement.trace)?;
    let active: Vec<_> = circuit
        .components
        .iter()
        .enumerate()
        .filter(|(_, component)| component.tolerance > 0.0)
        .map(|(index, _)| index)
        .collect();
    let passives: Vec<_> = circuit
        .components
        .iter()
        .enumerate()
        .filter(|(_, component)| component.device.source().is_none())
        .map(|(index, _)| index)
        .collect();
    let (evidence, runs, seed) = match method {
        ToleranceMethod::MonteCarlo { samples, seed } if (1..=100_000).contains(&samples) => {
            (Evidence::UniformSamples, samples, Some(seed))
        }
        ToleranceMethod::MonteCarlo { .. } => {
            return Err(Error::Limit("Monte Carlo requires 1–100000 samples"));
        }
        ToleranceMethod::Corners if active.len() <= 12 => {
            (Evidence::EndpointCorners, 1 << active.len(), None)
        }
        ToleranceMethod::Corners => {
            return Err(Error::Limit(
                "corners support at most 12 varying components",
            ));
        }
        ToleranceMethod::Sensitivity => (Evidence::LocalDerivative, 2 * passives.len(), None),
        ToleranceMethod::CertifiedDivider => (Evidence::CertifiedDivider, 0, None),
    };
    if runs > limits.max_points {
        return Err(Error::Limit("tolerance evaluation count"));
    }
    limits.work(system.n, circuit.components.len(), runs + 1, runs + 1)?;
    check_topology(circuit, Topology::Dc, None)?;
    let mut scratch = vec![Complex::ZERO; 2 * system.n];
    let mut overrides = vec![None; circuit.components.len()];
    let nominal = system.dc_sample(&overrides, column, &mut scratch, control)?;
    let mut result = Verification {
        verdict: Verdict::Indeterminate,
        evidence,
        measurement,
        nominal,
        statistics: None,
        certified: None,
        sensitivity: Vec::new(),
        witness: None,
        seed,
    };
    if evidence == Evidence::CertifiedDivider {
        if let Some((minimum, maximum)) = certificate(circuit, column) {
            let enclosure = Interval {
                low: minimum.low,
                high: maximum.high,
            };
            result.certified = Some(enclosure);
            if enclosure.low >= allowed.low && enclosure.high <= allowed.high {
                result.verdict = Verdict::Pass;
            } else if minimum.high < allowed.low || maximum.low > allowed.high {
                result.verdict = Verdict::Fail;
            }
        } else {
            result.evidence = Evidence::UnsupportedCertificate;
        }
        return Ok(result);
    }
    if evidence == Evidence::LocalDerivative {
        for index in passives {
            let component = &circuit.components[index];
            let value = component.device.nominal();
            let low = value * (1.0 - 1e-5);
            let high = value * (1.0 + 1e-5);
            if low <= 0.0 || low == high || !high.is_finite() {
                return Err(Error::Numerical(
                    "sensitivity perturbation outside representable range",
                ));
            }
            overrides[index] = Some(low);
            let below = system.dc_sample(&overrides, column, &mut scratch, control)?;
            overrides[index] = Some(high);
            let above = system.dc_sample(&overrides, column, &mut scratch, control)?;
            overrides[index] = None;
            let derivative = (above - below) / (high - low);
            if !derivative.is_finite() {
                return Err(Error::Numerical("nonfinite sensitivity derivative"));
            }
            let elasticity = (above - below) / nominal / ((high - low) / value);
            result.sensitivity.push(Sensitivity {
                component: component.name.clone(),
                derivative,
                elasticity: elasticity.is_finite().then_some(elasticity),
            });
        }
        return Ok(result);
    }
    for &index in &active {
        let component = &circuit.components[index];
        let value = component.device.nominal();
        let tolerance = component.tolerance;
        if value * (1.0 - tolerance) <= 0.0 || !(value * (1.0 + tolerance)).is_finite() {
            return Err(Error::Numerical(
                "tolerance range outside representable positive values",
            ));
        }
    }
    let mut rng = SplitMix64(seed.unwrap_or(0));
    let mut statistics = Accumulator::new();
    if outside(nominal, allowed) {
        result.verdict = Verdict::Fail;
        result.witness = Some(Witness {
            value: nominal,
            parameters: Vec::new(),
        });
    }
    for run in 0..runs {
        control.check()?;
        for (bit, &index) in active.iter().enumerate() {
            let component = &circuit.components[index];
            let direction = match evidence {
                Evidence::UniformSamples => 2.0 * rng.unit() - 1.0,
                _ if run & (1 << bit) != 0 => 1.0,
                _ => -1.0,
            };
            overrides[index] =
                Some(component.device.nominal() * (1.0 + component.tolerance * direction));
        }
        match system.dc_sample(&overrides, column, &mut scratch, control) {
            Ok(value) => {
                statistics.observe(value, allowed);
                if result.witness.is_none() && outside(value, allowed) {
                    result.verdict = Verdict::Fail;
                    result.witness = Some(Witness {
                        value,
                        parameters: active
                            .iter()
                            .filter_map(|&index| {
                                overrides[index]
                                    .map(|value| (circuit.components[index].name.clone(), value))
                            })
                            .collect(),
                    });
                }
            }
            Err(Error::Singular { .. } | Error::Numerical(_)) => {}
            Err(error) => return Err(error),
        }
    }
    result.statistics = Some(statistics.finish(runs, evidence));
    Ok(result)
}

fn outside(value: f64, allowed: Interval) -> bool {
    let slack = |bound: f64| 1e-10 * value.abs().max(bound.abs());
    (value < allowed.low && allowed.low - value > slack(allowed.low))
        || (value > allowed.high && value - allowed.high > slack(allowed.high))
}

fn certificate(circuit: &Circuit, column: Option<usize>) -> Option<(Interval, Interval)> {
    let output = column?.checked_add(1)?;
    if circuit.components.len() != 3 || circuit.nodes.len() != 3 || output > 2 {
        return None;
    }
    let input = 3 - output;
    let mut source_value = None;
    let mut high_side = None;
    let mut low_side = None;
    for component in &circuit.components {
        let connects = |a, b| {
            (component.positive, component.negative) == (a, b)
                || (component.positive, component.negative) == (b, a)
        };
        match component.device {
            Device::Voltage(source) if connects(input, 0) => {
                source_value = Some(if component.positive == input {
                    source.dc
                } else {
                    -source.dc
                });
            }
            Device::Resistor(value) if connects(input, output) => {
                high_side = Some(endpoints(value, component.tolerance))
            }
            Device::Resistor(value) if connects(output, 0) => {
                low_side = Some(endpoints(value, component.tolerance))
            }
            _ => return None,
        }
    }
    let source = source_value?;
    let (upper_min, upper_max) = high_side?;
    let (lower_min, lower_max) = low_side?;
    let minimum = divider(source, upper_max, lower_min)?;
    let maximum = divider(source, upper_min, lower_max)?;
    if source < 0.0 {
        Some((maximum, minimum))
    } else {
        Some((minimum, maximum))
    }
}

fn endpoints(nominal: f64, tolerance: f64) -> (Interval, Interval) {
    if tolerance == 0.0 {
        let exact = Interval {
            low: nominal,
            high: nominal,
        };
        return (exact, exact);
    }
    let product = |factor: f64| Interval {
        low: (nominal * factor.next_down()).next_down(),
        high: (nominal * factor.next_up()).next_up(),
    };
    (product(1.0 - tolerance), product(1.0 + tolerance))
}

fn divider(source: f64, upper: Interval, lower: Interval) -> Option<Interval> {
    if upper.low <= 0.0 || lower.low <= 0.0 {
        return None;
    }
    if source == 0.0 {
        return Some(Interval {
            low: 0.0,
            high: 0.0,
        });
    }
    let denominator_low = (upper.low + lower.high).next_down();
    let denominator_high = (upper.high + lower.low).next_up();
    if !denominator_low.is_finite() || !denominator_high.is_finite() || denominator_low <= 0.0 {
        return None;
    }
    let low = (source.abs() * (lower.low / denominator_high).next_down())
        .next_down()
        .max(0.0);
    let high = (source.abs() * (lower.high / denominator_low).next_up()).next_up();
    if !high.is_finite() {
        return None;
    }
    Some(if source > 0.0 {
        Interval { low, high }
    } else {
        Interval {
            low: -high,
            high: -low,
        }
    })
}
