use crate::Complex;
use std::{collections::HashMap, error, fmt};

#[derive(Debug, Clone, PartialEq)]
pub enum Error {
    Parse { line: usize, message: String },
    Limit(&'static str),
    Input(String),
    Circuit(String),
    Singular { pivot: usize },
    Numerical(&'static str),
    Cancelled,
}

impl fmt::Display for Error {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Parse { line, message } => write!(out, "line {line}: {message}"),
            Self::Limit(message) => write!(out, "resource limit: {message}"),
            Self::Input(message) | Self::Circuit(message) => out.write_str(message),
            Self::Singular { pivot } => write!(
                out,
                "singular or ill-conditioned matrix at pivot {}",
                pivot + 1
            ),
            Self::Numerical(message) => write!(out, "numerical failure: {message}"),
            Self::Cancelled => out.write_str("cancelled"),
        }
    }
}

impl error::Error for Error {}

#[derive(Debug, Clone, Copy)]
pub struct Limits {
    pub max_unknowns: usize,
    pub max_points: usize,
    pub max_values: usize,
    pub max_work: u64,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            max_unknowns: 256,
            max_points: 100_001,
            max_values: 1_000_000,
            max_work: 150_000_000,
        }
    }
}

impl Limits {
    pub const MAX_INPUT_BYTES: usize = 262_144;
    const MAX_LINE_BYTES: usize = 4096;
    const MAX_COMPONENTS: usize = 4096;
    const MAX_NODES: usize = 4097;

    pub(crate) fn unknowns(self, count: usize) -> Result<(), Error> {
        if count == 0 {
            return Err(Error::Circuit("circuit has no unknowns".into()));
        }
        if count > self.max_unknowns.min(512) {
            return Err(Error::Limit("MNA unknown count"));
        }
        Ok(())
    }

    pub(crate) fn work(
        self,
        unknowns: usize,
        components: usize,
        factorizations: usize,
        solves: usize,
    ) -> Result<(), Error> {
        let n = unknowns as u64;
        let f = factorizations as u64;
        let s = solves as u64;
        let cost = f
            .saturating_mul(n.pow(3) / 3)
            .saturating_add(s.saturating_mul(2 * n.pow(2) + 6 * components as u64 + 1));
        if cost > self.max_work.min(600_000_000) {
            return Err(Error::Limit("estimated dense solver work"));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Step {
    pub at: f64,
    pub after: f64,
}

#[derive(Debug, Clone, Copy)]
pub struct Source {
    pub dc: f64,
    pub ac: Complex,
    pub step: Option<Step>,
}

impl Source {
    pub(crate) fn at(self, time: f64) -> f64 {
        match self.step {
            Some(step) if time >= step.at => step.after,
            _ => self.dc,
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub enum Device {
    Resistor(f64),
    Capacitor(f64),
    Inductor(f64),
    Voltage(Source),
    Current(Source),
}

impl Device {
    pub(crate) fn source(self) -> Option<Source> {
        match self {
            Self::Voltage(source) | Self::Current(source) => Some(source),
            _ => None,
        }
    }

    pub(crate) fn nominal(self) -> f64 {
        match self {
            Self::Resistor(value) | Self::Capacitor(value) | Self::Inductor(value) => value,
            Self::Voltage(source) | Self::Current(source) => source.dc,
        }
    }

    pub(crate) fn with_value(self, value: f64) -> Self {
        match self {
            Self::Resistor(_) => Self::Resistor(value),
            Self::Capacitor(_) => Self::Capacitor(value),
            Self::Inductor(_) => Self::Inductor(value),
            Self::Voltage(mut source) => {
                source.dc = value;
                Self::Voltage(source)
            }
            Self::Current(mut source) => {
                source.dc = value;
                Self::Current(source)
            }
        }
    }

    pub(crate) fn has_branch(self) -> bool {
        matches!(self, Self::Voltage(_) | Self::Inductor(_))
    }
}

#[derive(Debug, Clone)]
pub struct Component {
    pub name: String,
    pub positive: usize,
    pub negative: usize,
    pub device: Device,
    pub tolerance: f64,
}

#[derive(Debug, Clone)]
pub struct Circuit {
    pub(crate) title: String,
    pub(crate) nodes: Vec<String>,
    pub(crate) components: Vec<Component>,
    pub(crate) ground_present: bool,
}

impl Circuit {
    pub fn title(&self) -> &str {
        &self.title
    }

    pub fn nodes(&self) -> &[String] {
        &self.nodes
    }

    pub fn components(&self) -> &[Component] {
        &self.components
    }

    pub fn parse(text: &str) -> Result<Self, Error> {
        if text.len() > Limits::MAX_INPUT_BYTES {
            return Err(Error::Limit("netlist exceeds 256 KiB"));
        }
        let mut circuit = Self {
            title: "Untitled circuit".into(),
            nodes: vec!["0".into()],
            components: Vec::new(),
            ground_present: false,
        };
        let mut nodes = HashMap::new();
        let mut elements = HashMap::new();
        let mut tolerances = HashMap::new();
        let mut title_seen = false;
        let mut ended = false;
        for (index, raw) in text.trim_start_matches('\u{feff}').lines().enumerate() {
            if raw.len() > Limits::MAX_LINE_BYTES {
                return Err(Error::Limit("netlist line exceeds 4096 bytes"));
            }
            let error = |message: &str| Error::Parse {
                line: index + 1,
                message: message.into(),
            };
            if raw
                .chars()
                .any(|character| character.is_control() && character != '\t')
            {
                return Err(error("control character in netlist"));
            }
            let line = raw.split(';').next().unwrap_or_default().trim();
            if line.is_empty() || line.starts_with('*') {
                continue;
            }
            if ended {
                return Err(error("content after .end"));
            }
            let fields: Vec<_> = line.split_ascii_whitespace().collect();
            let name = fields[0].to_ascii_lowercase();
            match name.as_str() {
                ".end" if fields.len() == 1 => ended = true,
                ".title" if fields.len() >= 2 && !title_seen => {
                    circuit.title = line[fields[0].len()..].trim().into();
                    title_seen = true;
                }
                ".tol" if fields.len() == 3 && valid_name(fields[1]) => {
                    let value = fields[2]
                        .strip_suffix('%')
                        .ok_or_else(|| error("use .tol NAME PERCENT%"))?;
                    let percent = value
                        .parse::<f64>()
                        .map_err(|_| error("invalid tolerance"))?;
                    if !percent.is_finite() || !(0.0..100.0).contains(&percent) {
                        return Err(error("tolerance must be in [0%, 100%)"));
                    }
                    if tolerances.len() >= Limits::MAX_COMPONENTS {
                        return Err(Error::Limit("too many tolerance declarations"));
                    }
                    if tolerances
                        .insert(fields[1].to_ascii_lowercase(), (percent / 100.0, index + 1))
                        .is_some()
                    {
                        return Err(error("duplicate tolerance"));
                    }
                }
                ".end" | ".title" | ".tol" => {
                    return Err(error("malformed or duplicate directive"));
                }
                _ if name.starts_with('.') => {
                    return Err(error(&format!("unsupported directive {}", fields[0])));
                }
                _ => {
                    if !valid_name(&name)
                        || !matches!(name.as_bytes()[0], b'r' | b'l' | b'c' | b'v' | b'i')
                    {
                        return Err(error(&format!(
                            "unsupported or invalid element {}",
                            fields[0]
                        )));
                    }
                    if fields.len() < 4 || !valid_name(fields[1]) || !valid_name(fields[2]) {
                        return Err(error("expected element name, two nodes, and a value"));
                    }
                    if circuit.components.len() >= Limits::MAX_COMPONENTS {
                        return Err(Error::Limit("too many components"));
                    }
                    if elements
                        .insert(name.clone(), circuit.components.len())
                        .is_some()
                    {
                        return Err(error("duplicate element name"));
                    }
                    let parse = |field: &str| {
                        read_number(field).map_err(|failure| error(&failure.to_string()))
                    };
                    let device = match name.as_bytes()[0] {
                        b'r' | b'l' | b'c' => {
                            if fields.len() != 4 {
                                return Err(error("passive element requires exactly one value"));
                            }
                            let value = parse(fields[3])?;
                            if value <= 0.0 {
                                return Err(error("passive value must be positive"));
                            }
                            match name.as_bytes()[0] {
                                b'r' => Device::Resistor(value),
                                b'l' => Device::Inductor(value),
                                _ => Device::Capacitor(value),
                            }
                        }
                        kind => {
                            let source = parse_source(&fields[3..], parse, error)?;
                            if kind == b'v' {
                                Device::Voltage(source)
                            } else {
                                Device::Current(source)
                            }
                        }
                    };
                    let positive = circuit.node(fields[1], &mut nodes)?;
                    let negative = circuit.node(fields[2], &mut nodes)?;
                    circuit.components.push(Component {
                        name,
                        positive,
                        negative,
                        device,
                        tolerance: 0.0,
                    });
                }
            }
        }
        if circuit.components.is_empty() {
            return Err(Error::Input("netlist contains no components".into()));
        }
        for (name, (tolerance, line)) in tolerances {
            let Some(&index) = elements.get(&name) else {
                return Err(Error::Parse {
                    line,
                    message: format!("unknown tolerance element {name}"),
                });
            };
            let component = &mut circuit.components[index];
            if component.device.source().is_some() {
                return Err(Error::Parse {
                    line,
                    message: "tolerances are supported on R, L, and C".into(),
                });
            }
            component.tolerance = tolerance;
        }
        Ok(circuit)
    }

    fn node(&mut self, field: &str, nodes: &mut HashMap<String, usize>) -> Result<usize, Error> {
        let name = field.to_ascii_lowercase();
        if matches!(name.as_str(), "0" | "gnd") {
            self.ground_present = true;
            return Ok(0);
        }
        if let Some(&index) = nodes.get(&name) {
            return Ok(index);
        }
        if self.nodes.len() >= Limits::MAX_NODES {
            return Err(Error::Limit("too many nodes"));
        }
        let index = self.nodes.len();
        self.nodes.push(name.clone());
        nodes.insert(name, index);
        Ok(index)
    }
}

fn valid_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 64
        && name
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'-'))
}

pub fn read_number(field: &str) -> Result<f64, Error> {
    let invalid = || Error::Input(format!("invalid numeric value {field:?}"));
    let lower = field.to_ascii_lowercase();
    let (number, factor) = [
        ("meg", 1e6),
        ("t", 1e12),
        ("g", 1e9),
        ("k", 1e3),
        ("m", 1e-3),
        ("u", 1e-6),
        ("n", 1e-9),
        ("p", 1e-12),
        ("f", 1e-15),
    ]
    .into_iter()
    .find_map(|(suffix, factor)| lower.strip_suffix(suffix).map(|number| (number, factor)))
    .unwrap_or((&lower, 1.0));
    let base = number.parse::<f64>().map_err(|_| invalid())?;
    let value = base * factor;
    if !value.is_finite()
        || (value == 0.0
            && number
                .split('e')
                .next()
                .unwrap_or_default()
                .bytes()
                .any(|byte| matches!(byte, b'1'..=b'9')))
    {
        return Err(invalid());
    }
    Ok(value)
}

fn parse_source(
    fields: &[&str],
    parse: impl Fn(&str) -> Result<f64, Error>,
    error: impl Fn(&str) -> Error,
) -> Result<Source, Error> {
    let mut source = Source {
        dc: 0.0,
        ac: Complex::ZERO,
        step: None,
    };
    let mut dc_seen = false;
    let mut ac_seen = false;
    let mut iter = fields.iter().copied().peekable();
    if let Some(field) = iter.peek()
        && !["dc", "ac", "step"]
            .iter()
            .any(|clause| field.eq_ignore_ascii_case(clause))
    {
        source.dc = parse(iter.next().unwrap_or_default())?;
        dc_seen = true;
    }
    while let Some(clause) = iter.next() {
        let mut number = || parse(iter.next().ok_or_else(|| error("missing source value"))?);
        match clause.to_ascii_lowercase().as_str() {
            "dc" if !dc_seen => {
                source.dc = number()?;
                dc_seen = true;
            }
            "ac" if !ac_seen => {
                let magnitude = number()?;
                let phase = number()?.rem_euclid(360.0).to_radians();
                if magnitude < 0.0 {
                    return Err(error("AC magnitude must be nonnegative"));
                }
                source.ac = Complex::new(magnitude * phase.cos(), magnitude * phase.sin());
                ac_seen = true;
            }
            "step" if source.step.is_none() => {
                let at = number()?;
                let after = number()?;
                if at < 0.0 {
                    return Err(error("step time must be nonnegative"));
                }
                source.step = Some(Step { at, after });
            }
            _ => {
                return Err(error(
                    "unsupported or duplicate source clause; use DC, AC or STEP",
                ));
            }
        }
    }
    Ok(source)
}
