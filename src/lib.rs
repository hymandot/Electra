mod report;

use electra_core::{
    Analysis, Circuit, Control, Interval, Limits, Measurement, Scale, ToleranceMethod,
    diagnose_with_control, read_number, simulate, verify,
};
pub use report::{Format, Plot, Report, plot};
use std::{
    error::Error,
    fs::{self, File, OpenOptions},
    io::{self, BufWriter, Read, Write},
    path::Path,
    sync::atomic::{AtomicU64, Ordering},
};

pub type AppResult<T> = Result<T, Box<dyn Error + Send + Sync>>;

const PROJECT_HEADER: &str = "ELECTRA-PROJECT 1";
const PROJECT_OVERHEAD: usize = 8192;

#[derive(Debug, Clone)]
pub enum Command {
    Analyze(Analysis, Vec<String>),
    Diagnose,
    Verify(Measurement, ToleranceMethod),
}

impl Command {
    pub fn parse(tokens: &[&str]) -> AppResult<Self> {
        let Some((&name, args)) = tokens.split_first() else {
            return Err("enter an analysis command".into());
        };
        let number = |index: usize| -> AppResult<f64> {
            Ok(read_number(
                args.get(index).ok_or("missing numeric argument")?,
            )?)
        };
        let count = |index: usize| -> AppResult<usize> {
            Ok(args.get(index).ok_or("missing point count")?.parse()?)
        };
        let (analysis, used) = match name {
            "dc" => (Analysis::Dc, 0),
            "sweep" => (
                Analysis::Sweep {
                    source: args.first().ok_or("missing source name")?.to_string(),
                    start: number(1)?,
                    stop: number(2)?,
                    points: count(3)?,
                },
                4,
            ),
            "ac" => {
                let (scale, used) = match args.get(3) {
                    Some(&"linear") => (Scale::Linear, 4),
                    Some(&"log") => (Scale::Log, 4),
                    _ => (Scale::Log, 3),
                };
                (
                    Analysis::Ac {
                        start: number(0)?,
                        stop: number(1)?,
                        points: count(2)?,
                        scale,
                    },
                    used,
                )
            }
            "tran" => (
                Analysis::Transient {
                    step: number(0)?,
                    stop: number(1)?,
                },
                2,
            ),
            "diagnose" if args.is_empty() => return Ok(Self::Diagnose),
            "verify" | "mc" | "corners" | "sensitivity" => {
                let trace = args
                    .first()
                    .filter(|trace| trace_name(trace))
                    .ok_or("verification requires a trace such as v(out)")?;
                let measurement = Measurement {
                    trace: trace.to_ascii_lowercase(),
                    allowed: Interval {
                        low: number(1)?,
                        high: number(2)?,
                    },
                };
                let method = match name {
                    "verify" if args.len() == 3 => ToleranceMethod::CertifiedDivider,
                    "mc" if args.len() == 5 => ToleranceMethod::MonteCarlo {
                        samples: count(3)?,
                        seed: args[4].parse()?,
                    },
                    "corners" if args.len() == 3 => ToleranceMethod::Corners,
                    "sensitivity" if args.len() == 3 => ToleranceMethod::Sensitivity,
                    _ => return Err("invalid verification arguments; see --help".into()),
                };
                return Ok(Self::Verify(measurement, method));
            }
            _ => return Err(format!("invalid command {name:?}; see --help").into()),
        };
        let traces = args[used..]
            .chunks(2)
            .map(|pair| match pair {
                ["--trace", label] if trace_name(label) => Ok(label.to_ascii_lowercase()),
                _ => Err("expected --trace v(node) or --trace i(element)".into()),
            })
            .collect::<AppResult<Vec<_>>>()?;
        Ok(Self::Analyze(analysis, traces))
    }

    pub fn text(&self) -> String {
        match self {
            Self::Diagnose => "diagnose".into(),
            Self::Verify(measurement, method) => {
                let (name, suffix) = match method {
                    ToleranceMethod::CertifiedDivider => ("verify", String::new()),
                    ToleranceMethod::MonteCarlo { samples, seed } => {
                        ("mc", format!(" {samples} {seed}"))
                    }
                    ToleranceMethod::Corners => ("corners", String::new()),
                    ToleranceMethod::Sensitivity => ("sensitivity", String::new()),
                };
                format!(
                    "{name} {} {} {}{suffix}",
                    measurement.trace, measurement.allowed.low, measurement.allowed.high
                )
            }
            Self::Analyze(analysis, traces) => {
                let mut text = match analysis {
                    Analysis::Dc => "dc".into(),
                    Analysis::Sweep {
                        source,
                        start,
                        stop,
                        points,
                    } => format!("sweep {source} {start} {stop} {points}"),
                    Analysis::Ac {
                        start,
                        stop,
                        points,
                        scale,
                    } => {
                        let scale = if *scale == Scale::Log {
                            "log"
                        } else {
                            "linear"
                        };
                        format!("ac {start} {stop} {points} {scale}")
                    }
                    Analysis::Transient { step, stop } => format!("tran {step} {stop}"),
                };
                for trace in traces {
                    text.push_str(" --trace ");
                    text.push_str(trace);
                }
                text
            }
        }
    }
}

fn trace_name(label: &str) -> bool {
    let label = label.to_ascii_lowercase();
    let inner = label
        .strip_prefix("v(")
        .or_else(|| label.strip_prefix("i("))
        .and_then(|name| name.strip_suffix(')'));
    inner.is_some_and(|name| {
        !name.is_empty()
            && name.len() <= 64
            && name
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'-'))
    })
}

pub struct Project {
    pub netlist: String,
    pub command: Command,
}

impl Project {
    pub fn new(netlist: String, command: Command) -> AppResult<Self> {
        if netlist.len() > Limits::MAX_INPUT_BYTES {
            return Err("netlist exceeds 256 KiB".into());
        }
        let text = command.text();
        if text.len() > PROJECT_OVERHEAD / 2 || text.chars().any(char::is_control) {
            return Err("project command exceeds limits".into());
        }
        Ok(Self { netlist, command })
    }

    pub fn read(path: &Path) -> AppResult<Self> {
        let text = read_bounded(path, Limits::MAX_INPUT_BYTES + PROJECT_OVERHEAD)?;
        let (header, content) = text.split_once('\n').ok_or("missing project header")?;
        if header.trim_end_matches('\r') != PROJECT_HEADER {
            return Err("unrecognized Electra project version".into());
        }
        let (command, netlist) = content.split_once('\n').ok_or("missing project command")?;
        if command.len() > PROJECT_OVERHEAD / 2 {
            return Err("project command exceeds limits".into());
        }
        Self::new(
            netlist.into(),
            Command::parse(&command.split_ascii_whitespace().collect::<Vec<_>>())?,
        )
    }

    pub fn write(&self, writer: &mut dyn Write) -> io::Result<()> {
        writeln!(writer, "{PROJECT_HEADER}")?;
        writeln!(writer, "{}", self.command.text())?;
        writer.write_all(self.netlist.as_bytes())
    }

    pub fn run(&self, control: &Control) -> AppResult<Report> {
        let circuit = Circuit::parse(&self.netlist)?;
        let title = circuit.title().to_owned();
        let data = match &self.command {
            Command::Analyze(analysis, traces) => {
                let selected: Vec<_> = traces.iter().map(String::as_str).collect();
                report::Data::Simulation(simulate(
                    &circuit,
                    analysis,
                    &selected,
                    Limits::default(),
                    control,
                )?)
            }
            Command::Diagnose => {
                report::Data::Diagnostics(diagnose_with_control(&circuit, control)?)
            }
            Command::Verify(measurement, method) => report::Data::Verification(verify(
                &circuit,
                measurement.clone(),
                *method,
                Limits::default(),
                control,
            )?),
        };
        Ok(Report { title, data })
    }
}

pub fn read_text(path: &Path) -> AppResult<String> {
    read_bounded(path, Limits::MAX_INPUT_BYTES)
}

fn read_bounded(path: &Path, limit: usize) -> AppResult<String> {
    if !fs::metadata(path)?.is_file() {
        return Err("input must be a regular file".into());
    }
    let file = File::open(path)?;
    if !file.metadata()?.is_file() {
        return Err("input must be a regular file".into());
    }
    let mut bytes = Vec::new();
    file.take(limit as u64 + 1).read_to_end(&mut bytes)?;
    if bytes.len() > limit {
        return Err("input exceeds the file size limit".into());
    }
    Ok(String::from_utf8(bytes)?)
}

pub fn write_output(
    path: Option<&Path>,
    write: impl FnOnce(&mut dyn Write) -> io::Result<()>,
) -> io::Result<()> {
    match path {
        Some(path) => write_file(path, false, write),
        None => {
            let mut writer = BufWriter::new(io::stdout().lock());
            write(&mut writer)?;
            writer.flush()
        }
    }
}

pub fn write_file(
    path: &Path,
    replace: bool,
    write: impl FnOnce(&mut dyn Write) -> io::Result<()>,
) -> io::Result<()> {
    static SEQUENCE: AtomicU64 = AtomicU64::new(0);
    let name = path
        .file_name()
        .ok_or_else(|| io::Error::other("missing file name"))?;
    let mut temporary = name.to_os_string();
    temporary.push(format!(
        ".electra-tmp-{}-{}",
        std::process::id(),
        SEQUENCE.fetch_add(1, Ordering::Relaxed)
    ));
    let temporary = path.with_file_name(temporary);
    let mut writer = BufWriter::new(
        OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&temporary)?,
    );
    let result = write(&mut writer)
        .and_then(|()| writer.flush())
        .and_then(|()| writer.get_ref().sync_all());
    drop(writer);
    let result = result.and_then(|()| {
        if replace {
            fs::rename(&temporary, path)
        } else {
            persist_new(&temporary, path)
        }
    });
    let _ = fs::remove_file(temporary);
    result
}

fn persist_new(source: &Path, destination: &Path) -> io::Result<()> {
    match fs::hard_link(source, destination) {
        Ok(()) => return Ok(()),
        Err(error) if error.kind() == io::ErrorKind::AlreadyExists => return Err(error),
        Err(_) => {}
    }
    let mut input = File::open(source)?;
    let mut output = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(destination)?;
    let result = io::copy(&mut input, &mut output).and_then(|_| output.sync_all());
    drop(output);
    if result.is_err() {
        let _ = fs::remove_file(destination);
    }
    result
}
