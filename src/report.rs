use crate::AppResult;
use electra_core::{Diagnostic, Evidence, Interval, ResultSet, Verdict, Verification};
use std::io::{self, Write};

#[derive(Debug, Clone, Copy)]
pub enum Format {
    Csv,
    Json,
    Html,
}

impl Format {
    pub fn parse(name: &str) -> AppResult<Self> {
        match name {
            "csv" => Ok(Self::Csv),
            "json" => Ok(Self::Json),
            "html" => Ok(Self::Html),
            _ => Err("format must be csv, json or html".into()),
        }
    }
}

pub(crate) enum Data {
    Simulation(ResultSet),
    Diagnostics(Vec<Diagnostic>),
    Verification(Verification),
}

pub struct Report {
    pub title: String,
    pub(crate) data: Data,
}

impl Report {
    pub fn default_format(&self) -> Format {
        match self.data {
            Data::Simulation(_) => Format::Csv,
            _ => Format::Json,
        }
    }

    pub fn exit_code(&self) -> u8 {
        match &self.data {
            Data::Diagnostics(findings) if !findings.is_empty() => 3,
            Data::Verification(result) if result.verdict == Verdict::Fail => 3,
            Data::Verification(result) if result.verdict == Verdict::Indeterminate => 4,
            _ => 0,
        }
    }

    pub fn simulation(&self) -> Option<&ResultSet> {
        match &self.data {
            Data::Simulation(result) => Some(result),
            _ => None,
        }
    }

    pub fn write(&self, writer: &mut dyn Write, format: Format) -> io::Result<()> {
        match format {
            Format::Csv => self.csv(writer),
            Format::Json => self.json(writer),
            Format::Html => self.html(writer),
        }
    }

    fn csv(&self, writer: &mut dyn Write) -> io::Result<()> {
        match &self.data {
            Data::Simulation(result) => {
                write!(writer, "{}", result.axis_label)?;
                for trace in &result.traces {
                    write!(
                        writer,
                        ",{}{}",
                        trace.label,
                        if result.complex { ".real" } else { "" }
                    )?;
                    if result.complex {
                        write!(
                            writer,
                            ",{}.imag,{}.magnitude,{}.phase_deg",
                            trace.label, trace.label, trace.label
                        )?;
                    }
                }
                writeln!(writer)?;
                for (index, axis) in result.axis.iter().enumerate() {
                    write!(writer, "{axis:.16e}")?;
                    for trace in &result.traces {
                        let value = trace.values[index];
                        write!(writer, ",{:.16e}", value.re)?;
                        if result.complex {
                            write!(
                                writer,
                                ",{:.16e},{:.16e},{:.16e}",
                                value.im,
                                value.magnitude(),
                                value.phase_degrees()
                            )?;
                        }
                    }
                    writeln!(writer)?;
                }
            }
            Data::Verification(result) => verification_csv(writer, result)?,
            Data::Diagnostics(findings) => {
                writeln!(writer, "code,message")?;
                for finding in findings {
                    writeln!(
                        writer,
                        "{:?},\"{}\"",
                        finding.code,
                        finding.message.replace('"', "\"\"")
                    )?;
                }
            }
        }
        Ok(())
    }

    fn json(&self, writer: &mut dyn Write) -> io::Result<()> {
        write!(writer, "{{\"title\":{},", json_string(&self.title))?;
        match &self.data {
            Data::Simulation(result) => {
                write!(
                    writer,
                    "\"kind\":\"simulation\",\"axis_label\":{},\"axis_unit\":{},\"log_axis\":{},\"axis\":[",
                    json_string(result.axis_label),
                    json_string(result.axis_unit),
                    result.log_axis
                )?;
                for (index, axis) in result.axis.iter().enumerate() {
                    comma(writer, index)?;
                    write!(writer, "{axis:.16e}")?;
                }
                write!(writer, "],\"traces\":[")?;
                for (index, trace) in result.traces.iter().enumerate() {
                    comma(writer, index)?;
                    write!(
                        writer,
                        "{{\"label\":{},\"unit\":{},\"values\":[",
                        json_string(&trace.label),
                        json_string(trace.unit)
                    )?;
                    for (index, value) in trace.values.iter().enumerate() {
                        comma(writer, index)?;
                        if result.complex {
                            write!(
                                writer,
                                "{{\"real\":{:.16e},\"imag\":{:.16e},\"magnitude\":{:.16e},\"phase_deg\":{:.16e}}}",
                                value.re,
                                value.im,
                                value.magnitude(),
                                value.phase_degrees()
                            )?;
                        } else {
                            write!(writer, "{:.16e}", value.re)?;
                        }
                    }
                    write!(writer, "]}}")?;
                }
                write!(writer, "]")?;
            }
            Data::Verification(result) => verification_json(writer, result)?,
            Data::Diagnostics(findings) => {
                write!(writer, "\"kind\":\"diagnostics\",\"diagnostics\":[")?;
                for (index, finding) in findings.iter().enumerate() {
                    comma(writer, index)?;
                    write!(
                        writer,
                        "{{\"code\":\"{:?}\",\"message\":{}}}",
                        finding.code,
                        json_string(&finding.message)
                    )?;
                }
                write!(writer, "]")?;
            }
        }
        writeln!(writer, "}}")
    }

    fn html(&self, writer: &mut dyn Write) -> io::Result<()> {
        let title = html_escape(&self.title);
        writeln!(
            writer,
            "<!doctype html><html lang=\"en\"><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width, initial-scale=1\"><title>{title} · Electra</title><style>body{{font:16px system-ui;color:#162739;background:#f4f7fa;margin:auto;max-width:72rem;padding:2rem}}header{{border-bottom:1px solid #9cadbe}}h1{{line-height:1.15}}pre,section{{background:#fff;border:1px solid #bac9d6;border-radius:8px;padding:1rem;overflow:auto}}svg{{display:block;width:100%;max-width:54rem}}pre{{max-height:28rem}}small{{color:#42576a}}</style><header><small>Electra / Circuit report</small><h1>{title}</h1></header>"
        )?;
        if let Some(result) = self.simulation() {
            writeln!(
                writer,
                "<h2>Results</h2><p>{} points · {} traces</p>",
                result.axis.len(),
                result.traces.len()
            )?;
            if result.traces.len() > 8 {
                writeln!(writer, "<p>Showing plots for the first 8 traces.</p>")?;
            }
            for (index, trace) in result.traces.iter().take(8).enumerate() {
                let label = html_escape(&trace.label);
                let projection = if result.complex { "mag" } else { "real" };
                if let Some(plot) = plot(result, index, projection, 1600) {
                    writeln!(
                        writer,
                        "<section><h3>{label} ({})</h3><svg role=\"img\" aria-label=\"{}\" viewBox=\"0 0 760 240\"><path d=\"M60 12V202H745\" fill=\"none\" stroke=\"#687e92\"/><polyline points=\"",
                        trace.unit,
                        if result.complex {
                            "Magnitude"
                        } else {
                            "Trace values"
                        }
                    )?;
                    for (x, y) in plot.points {
                        write!(writer, "{:.2},{:.2} ", 60.0 + 685.0 * x, 202.0 - 190.0 * y)?;
                    }
                    writeln!(
                        writer,
                        "\" fill=\"none\" stroke=\"#087c7b\" stroke-width=\"2\"/><text x=\"64\" y=\"24\">{:.6e}</text><text x=\"64\" y=\"195\">{:.6e}</text><text x=\"60\" y=\"222\">{:.6e}</text><text x=\"590\" y=\"222\">{:.6e}</text></svg><p>{} {}{}</p></section>",
                        plot.high,
                        plot.low,
                        plot.start,
                        plot.stop,
                        result.axis_label,
                        result.axis_unit,
                        if result.log_axis { " (log scale)" } else { "" }
                    )?;
                } else if let Some(value) = trace.values.first() {
                    writeln!(
                        writer,
                        "<p>{label} = {:.9e} {}</p>",
                        if result.complex {
                            value.magnitude()
                        } else {
                            value.re
                        },
                        trace.unit
                    )?;
                }
            }
        }
        writeln!(
            writer,
            "<h2>Data preview</h2><pre>{}</pre></html>",
            html_escape(&self.summary(25))
        )
    }

    pub fn summary(&self, max_rows: usize) -> String {
        use std::fmt::Write as _;
        let mut text = String::new();
        match &self.data {
            Data::Simulation(result) => {
                let _ = writeln!(
                    text,
                    "{} points   {} traces",
                    result.axis.len(),
                    result.traces.len()
                );
                for (trace_index, trace) in result.traces.iter().take(32).enumerate() {
                    if max_rows > 0 && trace_index >= max_rows {
                        break;
                    }
                    let (first, last) = (trace.values.first(), trace.values.last());
                    if let (Some(first), Some(last)) = (first, last) {
                        let _ = writeln!(
                            text,
                            "{}   {:.9e} … {:.9e} {}{}",
                            trace.label,
                            if result.complex {
                                first.magnitude()
                            } else {
                                first.re
                            },
                            if result.complex {
                                last.magnitude()
                            } else {
                                last.re
                            },
                            trace.unit,
                            if result.complex { " magnitude" } else { "" }
                        );
                    }
                }
                if result.traces.len() > max_rows.min(32) && max_rows > 0 {
                    let _ = writeln!(
                        text,
                        "Additional traces are available in the CSV and JSON exports."
                    );
                }
            }
            Data::Verification(result) => {
                let _ = writeln!(
                    text,
                    "{:?} · {:?}\n{} nominal {:.9e} · allowed [{:.9e}, {:.9e}]",
                    result.verdict,
                    result.evidence,
                    result.measurement.trace,
                    result.nominal,
                    result.measurement.allowed.low,
                    result.measurement.allowed.high
                );
                if let Some(range) = result.certified {
                    let _ = writeln!(
                        text,
                        "Certified enclosure [{:.10e}, {:.10e}]",
                        range.low, range.high
                    );
                }
                if let Some(statistics) = &result.statistics {
                    let _ = writeln!(
                        text,
                        "Solved {} of {} trials · {} within constraint",
                        statistics.solved, statistics.attempted, statistics.inside
                    );
                    if let Some(range) = statistics.observed {
                        let _ = writeln!(
                            text,
                            "Observed range [{:.9e}, {:.9e}]",
                            range.low, range.high
                        );
                    }
                    if let Some(mean) = statistics.mean {
                        let _ = writeln!(text, "Sample mean {mean:.9e}");
                    }
                    if let Some(deviation) = statistics.sample_deviation {
                        let _ = writeln!(text, "Sample standard deviation {deviation:.9e}");
                    }
                }
                if let Some(seed) = result.seed {
                    let _ = writeln!(text, "Seed {seed}");
                }
                if let Some(witness) = &result.witness {
                    let _ = writeln!(text, "Numerical violation at {:.9e}", witness.value);
                    for (name, value) in witness.parameters.iter().take(max_rows) {
                        let _ = writeln!(text, "  {name} = {value:.9e}");
                    }
                }
                for entry in result.sensitivity.iter().take(max_rows) {
                    let _ = writeln!(
                        text,
                        "{}   derivative {:.9e}",
                        entry.component, entry.derivative
                    );
                }
                if !matches!(result.evidence, Evidence::CertifiedDivider) {
                    let _ = writeln!(
                        text,
                        "Whole-range certification is unavailable for this result."
                    );
                }
            }
            Data::Diagnostics(findings) => {
                if findings.is_empty() {
                    text.push_str("No operating-point issues detected.");
                }
                for finding in findings.iter().take(max_rows) {
                    let _ = writeln!(text, "{:?}  {}", finding.code, finding.message);
                }
                if findings.len() > max_rows {
                    let _ = writeln!(
                        text,
                        "{} additional findings. Export CSV or JSON for details.",
                        findings.len() - max_rows
                    );
                }
            }
        }
        text
    }
}

pub struct Plot {
    pub points: Vec<(f64, f64)>,
    pub low: f64,
    pub high: f64,
    pub start: f64,
    pub stop: f64,
}

pub fn plot(result: &ResultSet, index: usize, projection: &str, budget: usize) -> Option<Plot> {
    let trace = result.traces.get(index)?;
    if trace.values.len() < 2 || budget < 4 {
        return None;
    }
    let ordinate = |index: usize| {
        let value = trace.values[index];
        match projection {
            "mag" => value.magnitude(),
            "phase" => value.phase_degrees(),
            _ => value.re,
        }
    };
    let start = *result.axis.first()?;
    let stop = *result.axis.last()?;
    let (low, high) = (0..trace.values.len())
        .map(ordinate)
        .fold((f64::INFINITY, f64::NEG_INFINITY), |(low, high), value| {
            (low.min(value), high.max(value))
        });
    let normalize = |value: f64, a: f64, b: f64| {
        if a == b {
            return 0.5;
        }
        let scale = a.abs().max(b.abs());
        (value / scale - a / scale) / (b / scale - a / scale)
    };
    let mut points = Vec::new();
    let mut point = |index: usize| {
        let axis = result.axis[index];
        let x = if result.log_axis {
            normalize(axis.ln(), start.ln(), stop.ln())
        } else {
            normalize(axis, start, stop)
        };
        points.push((x, normalize(ordinate(index), low, high)));
    };
    let len = trace.values.len();
    let stride = len.div_ceil((budget - 2) / 2);
    point(0);
    for chunk in (1..len - 1).step_by(stride) {
        let end = (chunk + stride).min(len - 1);
        let (mut min, mut max) = (chunk, chunk);
        for index in chunk + 1..end {
            if ordinate(index) < ordinate(min) {
                min = index;
            }
            if ordinate(index) > ordinate(max) {
                max = index;
            }
        }
        point(min.min(max));
        if min != max {
            point(min.max(max));
        }
    }
    point(len - 1);
    Some(Plot {
        points,
        low,
        high,
        start,
        stop,
    })
}

fn comma(writer: &mut dyn Write, index: usize) -> io::Result<()> {
    if index > 0 {
        write!(writer, ",")?;
    }
    Ok(())
}

fn json_string(text: &str) -> String {
    use std::fmt::Write as _;
    let mut output = String::from("\"");
    for character in text.chars() {
        match character {
            '"' => output.push_str("\\\""),
            '\\' => output.push_str("\\\\"),
            character if character <= '\u{1f}' => {
                let _ = write!(output, "\\u{:04x}", character as u32);
            }
            _ => output.push(character),
        }
    }
    output.push('"');
    output
}

fn html_escape(text: &str) -> String {
    let mut output = String::with_capacity(text.len());
    for character in text.chars() {
        match character {
            '&' => output.push_str("&amp;"),
            '<' => output.push_str("&lt;"),
            '>' => output.push_str("&gt;"),
            '"' => output.push_str("&quot;"),
            '\'' => output.push_str("&#39;"),
            _ => output.push(character),
        }
    }
    output
}

fn verification_csv(writer: &mut dyn Write, result: &Verification) -> io::Result<()> {
    writeln!(writer, "field,name,value")?;
    writeln!(writer, "constraint,trace,{}", result.measurement.trace)?;
    writeln!(
        writer,
        "constraint,low,{:.16e}\nconstraint,high,{:.16e}",
        result.measurement.allowed.low, result.measurement.allowed.high
    )?;
    writeln!(
        writer,
        "result,verdict,{:?}\nresult,evidence,{:?}\nresult,nominal,{:.16e}",
        result.verdict, result.evidence, result.nominal
    )?;
    if let Some(seed) = result.seed {
        writeln!(writer, "result,seed,{seed}")?;
    }
    if let Some(interval) = result.certified {
        writeln!(
            writer,
            "certified,low,{:.16e}\ncertified,high,{:.16e}",
            interval.low, interval.high
        )?;
    }
    if let Some(stats) = &result.statistics {
        writeln!(
            writer,
            "statistics,attempted,{}\nstatistics,solved,{}\nstatistics,inside,{}",
            stats.attempted, stats.solved, stats.inside
        )?;
        if let Some(range) = stats.observed {
            writeln!(
                writer,
                "observed,low,{:.16e}\nobserved,high,{:.16e}",
                range.low, range.high
            )?;
        }
        for (name, number) in [
            ("mean", stats.mean),
            ("sample_deviation", stats.sample_deviation),
        ] {
            if let Some(number) = number {
                writeln!(writer, "statistics,{name},{number:.16e}")?;
            }
        }
    }
    for entry in &result.sensitivity {
        writeln!(
            writer,
            "derivative,{},{}",
            entry.component, entry.derivative
        )?;
        if let Some(value) = entry.elasticity {
            writeln!(writer, "elasticity,{},{}", entry.component, value)?;
        }
    }
    if let Some(witness) = &result.witness {
        writeln!(writer, "witness,output,{:.16e}", witness.value)?;
        for (name, value) in &witness.parameters {
            writeln!(writer, "witness_parameter,{name},{value:.16e}")?;
        }
    }
    Ok(())
}

fn verification_json(writer: &mut dyn Write, result: &Verification) -> io::Result<()> {
    write!(
        writer,
        "\"kind\":\"verification\",\"verdict\":\"{:?}\",\"evidence\":\"{:?}\",\"trace\":{},\"allowed\":{},\"nominal\":{:.16e},\"certified\":{}",
        result.verdict,
        result.evidence,
        json_string(&result.measurement.trace),
        json_interval(Some(result.measurement.allowed)),
        result.nominal,
        json_interval(result.certified)
    )?;
    if let Some(seed) = result.seed {
        write!(writer, ",\"seed\":\"{seed}\"")?;
    }
    if let Some(stats) = &result.statistics {
        write!(
            writer,
            ",\"statistics\":{{\"attempted\":{},\"solved\":{},\"inside\":{},\"observed\":{},\"mean\":{},\"sample_deviation\":{}}}",
            stats.attempted,
            stats.solved,
            stats.inside,
            json_interval(stats.observed),
            json_number(stats.mean),
            json_number(stats.sample_deviation)
        )?;
    }
    if let Some(witness) = &result.witness {
        write!(
            writer,
            ",\"witness\":{{\"value\":{:.16e},\"parameters\":{{",
            witness.value
        )?;
        for (index, (name, value)) in witness.parameters.iter().enumerate() {
            comma(writer, index)?;
            write!(writer, "{}:{value:.16e}", json_string(name))?;
        }
        write!(writer, "}}}}")?;
    }
    write!(writer, ",\"sensitivity\":[")?;
    for (index, entry) in result.sensitivity.iter().enumerate() {
        comma(writer, index)?;
        write!(
            writer,
            "{{\"component\":{},\"derivative\":{:.16e},\"elasticity\":{}}}",
            json_string(&entry.component),
            entry.derivative,
            json_number(entry.elasticity)
        )?;
    }
    write!(writer, "]")
}

fn json_interval(interval: Option<Interval>) -> String {
    interval.map_or_else(
        || "null".into(),
        |interval| format!("[{:.16e},{:.16e}]", interval.low, interval.high),
    )
}

fn json_number(number: Option<f64>) -> String {
    number.map_or_else(|| "null".into(), |number| format!("{number:.16e}"))
}
