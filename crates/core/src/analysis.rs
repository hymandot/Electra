use crate::{
    Circuit, Complex, Device, Error, Limits, allocate,
    diagnostic::{Topology, topology},
    numeric::Factor,
};
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};

#[derive(Debug, Default, Clone)]
pub struct Control(Arc<AtomicBool>);

impl Control {
    pub fn cancel(&self) {
        self.0.store(true, Ordering::Relaxed);
    }

    pub(crate) fn check(&self) -> Result<(), Error> {
        if self.0.load(Ordering::Relaxed) {
            return Err(Error::Cancelled);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Scale {
    Linear,
    Log,
}

#[derive(Debug, Clone)]
pub enum Analysis {
    Dc,
    Sweep {
        source: String,
        start: f64,
        stop: f64,
        points: usize,
    },
    Ac {
        start: f64,
        stop: f64,
        points: usize,
        scale: Scale,
    },
    Transient {
        step: f64,
        stop: f64,
    },
}

#[derive(Debug, Clone)]
pub struct Trace {
    pub label: String,
    pub unit: &'static str,
    pub values: Vec<Complex>,
}

#[derive(Debug, Clone)]
pub struct ResultSet {
    pub axis_label: &'static str,
    pub axis_unit: &'static str,
    pub axis: Vec<f64>,
    pub traces: Vec<Trace>,
    pub complex: bool,
    pub log_axis: bool,
}

#[derive(Clone, Copy)]
enum Mode {
    Dc,
    Ac(f64),
    Transient(f64),
}

pub(crate) struct System<'a> {
    circuit: &'a Circuit,
    branches: Vec<Option<usize>>,
    pub(crate) n: usize,
}

impl<'a> System<'a> {
    pub(crate) fn new(circuit: &'a Circuit, limits: Limits) -> Result<Self, Error> {
        let mut n = circuit.nodes.len() - 1;
        let mut branches = Vec::with_capacity(circuit.components.len());
        for component in &circuit.components {
            let branch = component.device.has_branch().then_some(n);
            n += usize::from(branch.is_some());
            branches.push(branch);
        }
        limits.unknowns(n)?;
        Ok(Self {
            circuit,
            branches,
            n,
        })
    }

    fn columns(&self) -> Vec<(String, &'static str)> {
        let mut columns: Vec<_> = self
            .circuit
            .nodes
            .iter()
            .skip(1)
            .map(|name| (format!("v({name})"), "V"))
            .collect();
        columns.extend(
            self.circuit
                .components
                .iter()
                .filter(|component| component.device.has_branch())
                .map(|component| (format!("i({})", component.name), "A")),
        );
        columns
    }

    pub(crate) fn column(&self, label: &str) -> Result<Option<usize>, Error> {
        let invalid = || {
            Error::Input(format!(
                "unknown trace {label:?}; use v(node) or i(voltage_source_or_inductor)"
            ))
        };
        let kind = label.get(..2).ok_or_else(invalid)?;
        let name = label
            .get(2..)
            .and_then(|value| value.strip_suffix(')'))
            .ok_or_else(invalid)?;
        if kind.eq_ignore_ascii_case("v(") {
            if name.eq_ignore_ascii_case("gnd") {
                return Ok(None);
            }
            return self
                .circuit
                .nodes
                .iter()
                .position(|node| node.eq_ignore_ascii_case(name))
                .map(node_index)
                .ok_or_else(invalid);
        }
        if kind.eq_ignore_ascii_case("i(") {
            return self
                .circuit
                .components
                .iter()
                .zip(&self.branches)
                .find_map(|(component, &branch)| {
                    if component.name.eq_ignore_ascii_case(name) {
                        branch
                    } else {
                        None
                    }
                })
                .map(Some)
                .ok_or_else(invalid);
        }
        Err(invalid())
    }

    fn factor(
        &self,
        mode: Mode,
        overrides: &[Option<f64>],
        control: &Control,
    ) -> Result<Factor, Error> {
        let n_squared = self.n * self.n;
        let mut matrix = allocate(n_squared)?;
        matrix.resize(n_squared, Complex::ZERO);
        let mut add = |row: Option<usize>, column: Option<usize>, value: Complex| {
            if let (Some(row), Some(column)) = (row, column) {
                matrix[row * self.n + column] += value;
            }
        };
        for (index, component) in self.circuit.components.iter().enumerate() {
            let a = node_index(component.positive);
            let b = node_index(component.negative);
            let device = overrides
                .get(index)
                .copied()
                .flatten()
                .map_or(component.device, |value| component.device.with_value(value));
            let (admittance, impedance) = match device {
                Device::Resistor(value) => (Complex::real(value.recip()), Complex::ZERO),
                Device::Capacitor(value) => (
                    match mode {
                        Mode::Dc => Complex::ZERO,
                        Mode::Ac(omega) => Complex::new(0.0, omega * value),
                        Mode::Transient(step) => Complex::real(value / step),
                    },
                    Complex::ZERO,
                ),
                Device::Inductor(value) => (
                    Complex::ZERO,
                    match mode {
                        Mode::Dc => Complex::ZERO,
                        Mode::Ac(omega) => Complex::new(0.0, omega * value),
                        Mode::Transient(step) => Complex::real(value / step),
                    },
                ),
                Device::Voltage(_) | Device::Current(_) => (Complex::ZERO, Complex::ZERO),
            };
            if a != b {
                add(a, a, admittance);
                add(b, b, admittance);
                add(a, b, -admittance);
                add(b, a, -admittance);
            }
            if let Some(branch) = self.branches[index] {
                let branch = Some(branch);
                if a != b {
                    add(a, branch, Complex::ONE);
                    add(b, branch, -Complex::ONE);
                    add(branch, a, Complex::ONE);
                    add(branch, b, -Complex::ONE);
                }
                add(branch, branch, -impedance);
            }
        }
        Factor::new(matrix, self.n, control)
    }

    fn rhs(
        &self,
        output: &mut [Complex],
        mode: Mode,
        time: f64,
        previous: &[Complex],
        override_source: Option<(usize, f64)>,
    ) {
        output.fill(Complex::ZERO);
        for (index, component) in self.circuit.components.iter().enumerate() {
            let a = node_index(component.positive);
            let b = node_index(component.negative);
            if let Some(source) = component.device.source() {
                let value = match mode {
                    Mode::Dc => Complex::real(
                        override_source
                            .filter(|&(device, _)| device == index)
                            .map_or(source.dc, |(_, value)| value),
                    ),
                    Mode::Ac(_) => source.ac,
                    Mode::Transient(_) => Complex::real(source.at(time)),
                };
                if let Some(branch) = self.branches[index] {
                    output[branch] += value;
                } else if a != b {
                    inject(output, a, b, -value);
                }
            }
            if let Mode::Transient(step) = mode {
                match component.device {
                    Device::Capacitor(value) if a != b => {
                        let drop = lookup(previous, a) - lookup(previous, b);
                        inject(output, a, b, Complex::real(value / step) * drop);
                    }
                    Device::Inductor(value) => {
                        if let Some(branch) = self.branches[index] {
                            output[branch] -= Complex::real(value / step) * previous[branch];
                        }
                    }
                    _ => {}
                }
            }
        }
    }

    pub(crate) fn dc_sample(
        &self,
        overrides: &[Option<f64>],
        column: Option<usize>,
        scratch: &mut [Complex],
        control: &Control,
    ) -> Result<f64, Error> {
        control.check()?;
        let (rhs, state) = scratch.split_at_mut(self.n);
        let factor = self.factor(Mode::Dc, overrides, control)?;
        self.rhs(rhs, Mode::Dc, 0.0, &[], None);
        factor.solve(rhs, state)?;
        Ok(lookup(state, column).re)
    }
}

fn lookup(values: &[Complex], index: Option<usize>) -> Complex {
    index.map_or(Complex::ZERO, |index| values[index])
}

fn node_index(node: usize) -> Option<usize> {
    node.checked_sub(1)
}

fn inject(output: &mut [Complex], a: Option<usize>, b: Option<usize>, value: Complex) {
    if let Some(index) = a {
        output[index] += value;
    }
    if let Some(index) = b {
        output[index] -= value;
    }
}

pub(crate) fn check_topology(
    circuit: &Circuit,
    analysis: Topology,
    override_source: Option<(usize, f64)>,
) -> Result<(), Error> {
    let findings = topology(circuit, analysis, override_source);
    if let Some(finding) = findings.first() {
        return Err(Error::Circuit(finding.message.clone()));
    }
    Ok(())
}

pub(crate) fn diagnostic_solve(circuit: &Circuit, control: &Control) -> Result<(), Error> {
    let limits = Limits::default();
    let system = System::new(circuit, limits)?;
    limits.work(system.n, circuit.components.len(), 1, 1)?;
    system.dc_sample(&[], None, &mut vec![Complex::ZERO; 2 * system.n], control)?;
    Ok(())
}

enum Plan {
    Dc,
    Sweep(usize, f64, f64, usize, &'static str),
    Ac(f64, f64, usize, Scale),
    Transient {
        step: f64,
        stop: f64,
        steps: usize,
        final_step: f64,
    },
}

impl Plan {
    fn new(circuit: &Circuit, analysis: &Analysis, limits: Limits) -> Result<Self, Error> {
        let cap = limits.max_points.min(100_001);
        let check_count = |points: usize| {
            if points == 0 || points > cap {
                return Err(Error::Limit("analysis point count"));
            }
            Ok(())
        };
        let plan = match analysis {
            Analysis::Dc => {
                check_count(1)?;
                Self::Dc
            }
            Analysis::Sweep {
                source,
                start,
                stop,
                points,
            } => {
                check_count(*points)?;
                check_span(*start, *stop, *points)?;
                let (index, component) = circuit
                    .components
                    .iter()
                    .enumerate()
                    .find(|(_, component)| {
                        component.name.eq_ignore_ascii_case(source)
                            && component.device.source().is_some()
                    })
                    .ok_or_else(|| {
                        Error::Input(format!("unknown independent source {source:?}"))
                    })?;
                let unit = if matches!(component.device, Device::Voltage(_)) {
                    "V"
                } else {
                    "A"
                };
                Self::Sweep(index, *start, *stop, *points, unit)
            }
            Analysis::Ac {
                start,
                stop,
                points,
                scale,
            } => {
                check_count(*points)?;
                check_span(*start, *stop, *points)?;
                if *start <= 0.0 || *stop < *start || *stop > f64::MAX / std::f64::consts::TAU {
                    return Err(Error::Input(
                        "AC frequencies must be positive, finite and ascending".into(),
                    ));
                }
                Self::Ac(*start, *stop, *points, *scale)
            }
            Analysis::Transient { step, stop } => {
                if !step.is_finite() || !stop.is_finite() || *step <= 0.0 || *stop <= 0.0 {
                    return Err(Error::Input(
                        "transient step and stop must be finite and positive".into(),
                    ));
                }
                let ratio = stop / step;
                if !ratio.is_finite() || ratio > cap as f64 {
                    return Err(Error::Limit("transient point count"));
                }
                let nearest = ratio.round();
                let equal_grid =
                    nearest >= 1.0 && (ratio - nearest).abs() <= 8.0 * f64::EPSILON * nearest;
                let steps = if equal_grid {
                    nearest as usize
                } else {
                    (ratio.ceil() as usize).max(1)
                };
                check_count(steps + 1)?;
                let final_step = if equal_grid {
                    *step
                } else {
                    stop - (steps - 1) as f64 * step
                };
                if final_step <= 0.0 {
                    return Err(Error::Numerical("transient step is below time precision"));
                }
                Self::Transient {
                    step: *step,
                    stop: *stop,
                    steps,
                    final_step,
                }
            }
        };
        Ok(plan)
    }

    fn points(&self) -> usize {
        match *self {
            Self::Dc => 1,
            Self::Sweep(_, _, _, points, _) | Self::Ac(_, _, points, _) => points,
            Self::Transient { steps, .. } => steps + 1,
        }
    }
}

fn check_span(start: f64, stop: f64, points: usize) -> Result<(), Error> {
    if !start.is_finite() || !stop.is_finite() || (points == 1 && start != stop) {
        return Err(Error::Input(
            "range must be finite; one point requires equal endpoints".into(),
        ));
    }
    Ok(())
}

fn lerp(start: f64, stop: f64, index: usize, points: usize) -> f64 {
    if index == 0 {
        return start;
    }
    if index + 1 == points {
        return stop;
    }
    let fraction = index as f64 / (points - 1) as f64;
    (1.0 - fraction) * start + fraction * stop
}

pub fn simulate(
    circuit: &Circuit,
    analysis: &Analysis,
    selection: &[&str],
    limits: Limits,
    control: &Control,
) -> Result<ResultSet, Error> {
    control.check()?;
    let system = System::new(circuit, limits)?;
    let plan = Plan::new(circuit, analysis, limits)?;
    let points = plan.points();
    let factorizations = match plan {
        Plan::Ac(..) => points,
        Plan::Transient {
            step,
            final_step,
            steps,
            ..
        } => 2 + usize::from(steps > 1 && step != final_step),
        _ => 1,
    };
    limits.work(system.n, circuit.components.len(), factorizations, points)?;
    let trace_count = if selection.is_empty() {
        system.n
    } else {
        selection.len()
    };
    if points.saturating_mul(trace_count) > limits.max_values.min(1_000_000) || trace_count > 513 {
        return Err(Error::Limit("result size; select fewer traces or points"));
    }
    let columns = system.columns();
    let selected: Vec<_> = if selection.is_empty() {
        (0..system.n).map(Some).collect()
    } else {
        selection
            .iter()
            .map(|label| system.column(label))
            .collect::<Result<_, _>>()?
    };
    let (axis_label, axis_unit, complex, log_axis) = match plan {
        Plan::Dc => ("operating_point", "", false, false),
        Plan::Sweep(_, _, _, _, unit) => ("source", unit, false, false),
        Plan::Ac(_, _, _, scale) => ("frequency", "Hz", true, scale == Scale::Log),
        Plan::Transient { .. } => ("time", "s", false, false),
    };
    let mut result = ResultSet {
        axis_label,
        axis_unit,
        complex,
        log_axis,
        axis: allocate(points)?,
        traces: selected
            .iter()
            .map(|column| {
                let (label, unit) =
                    column.map_or_else(|| ("v(0)".into(), "V"), |column| columns[column].clone());
                Ok(Trace {
                    label,
                    unit,
                    values: allocate(points)?,
                })
            })
            .collect::<Result<_, Error>>()?,
    };
    let mut record = |axis, state: &[Complex]| {
        result.axis.push(axis);
        for (trace, &column) in result.traces.iter_mut().zip(&selected) {
            trace.values.push(lookup(state, column));
        }
    };
    let override_source = match plan {
        Plan::Sweep(index, start, ..) => Some((index, start)),
        _ => None,
    };
    check_topology(
        circuit,
        if complex { Topology::Ac } else { Topology::Dc },
        override_source,
    )?;
    let mut rhs = vec![Complex::ZERO; system.n];
    let mut state = rhs.clone();
    match plan {
        Plan::Dc | Plan::Sweep(..) => {
            let factor = system.factor(Mode::Dc, &[], control)?;
            for point in 0..points {
                control.check()?;
                let (axis, override_source) = match plan {
                    Plan::Sweep(index, start, stop, points, _) => {
                        let value = lerp(start, stop, point, points);
                        (value, Some((index, value)))
                    }
                    _ => (0.0, None),
                };
                system.rhs(&mut rhs, Mode::Dc, 0.0, &[], override_source);
                factor.solve(&rhs, &mut state)?;
                record(axis, &state);
            }
        }
        Plan::Ac(start, stop, points, scale) => {
            for point in 0..points {
                control.check()?;
                let frequency = match scale {
                    Scale::Log if point > 0 && point + 1 < points => {
                        lerp(start.ln(), stop.ln(), point, points).exp()
                    }
                    _ => lerp(start, stop, point, points),
                };
                let mode = Mode::Ac(std::f64::consts::TAU * frequency);
                let factor = system.factor(mode, &[], control)?;
                system.rhs(&mut rhs, mode, 0.0, &[], None);
                factor.solve(&rhs, &mut state)?;
                record(frequency, &state);
            }
        }
        Plan::Transient {
            step,
            stop,
            steps,
            final_step,
        } => {
            {
                let dc = system.factor(Mode::Dc, &[], control)?;
                system.rhs(&mut rhs, Mode::Dc, 0.0, &[], None);
                dc.solve(&rhs, &mut state)?;
            }
            record(0.0, &state);
            let regular = (steps > 1 || step == final_step)
                .then(|| system.factor(Mode::Transient(step), &[], control))
                .transpose()?;
            let shortened = (step != final_step)
                .then(|| system.factor(Mode::Transient(final_step), &[], control))
                .transpose()?;
            let mut next = state.clone();
            for point in 1..=steps {
                control.check()?;
                let (time, size, factor) = if point == steps {
                    (stop, final_step, shortened.as_ref().or(regular.as_ref()))
                } else {
                    (point as f64 * step, step, regular.as_ref())
                };
                system.rhs(&mut rhs, Mode::Transient(size), time, &state, None);
                factor
                    .ok_or(Error::Numerical("missing transient factor"))?
                    .solve(&rhs, &mut next)?;
                std::mem::swap(&mut next, &mut state);
                record(time, &state);
            }
        }
    }
    Ok(result)
}
