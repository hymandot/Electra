use electra::{Command, Format, Project, read_text, write_output};
use std::{env, io, io::Write, path::Path, process::ExitCode};

const HELP: &str = "Electra — offline circuit analysis

electra dc INPUT [options]
electra sweep INPUT SOURCE START STOP POINTS [options]
electra ac INPUT START STOP POINTS [log|linear] [options]
electra tran INPUT STEP STOP [options]
electra diagnose INPUT [export options]
electra verify INPUT TRACE LOWER UPPER [export options]
electra mc INPUT TRACE LOWER UPPER SAMPLES SEED [export options]
electra corners INPUT TRACE LOWER UPPER [export options]
electra sensitivity INPUT TRACE LOWER UPPER [export options]
electra project-save INPUT PROJECT [COMMAND ...]
electra project-run PROJECT [export options]

Options: --trace LABEL (repeatable), --format csv|json|html, --output PATH
Trace examples: 'v(out)', 'i(v1)'. Existing output files are preserved.
";

fn main() -> ExitCode {
    match run() {
        Ok(code) => ExitCode::from(code),
        Err(error) => {
            if error
                .downcast_ref::<io::Error>()
                .is_some_and(|error| error.kind() == io::ErrorKind::BrokenPipe)
            {
                return ExitCode::SUCCESS;
            }
            eprintln!("electra: {error}");
            ExitCode::from(2)
        }
    }
}

fn run() -> electra::AppResult<u8> {
    let args: Vec<_> = env::args_os().skip(1).collect();
    let Some(name) = args.first().and_then(|value| value.to_str()) else {
        write!(io::stdout().lock(), "{HELP}")?;
        return Ok(if args.is_empty() { 0 } else { 2 });
    };
    if matches!(name, "-h" | "--help" | "help") {
        write!(io::stdout().lock(), "{HELP}")?;
        return Ok(0);
    }
    if matches!(name, "-V" | "--version") {
        writeln!(io::stdout().lock(), "Electra {}", env!("CARGO_PKG_VERSION"))?;
        return Ok(0);
    }
    let input = args.get(1).ok_or("an input file is required; see --help")?;
    let input = Path::new(input);
    if name == "project-save" {
        let path = Path::new(args.get(2).ok_or("a project output path is required")?);
        let text = read_text(input)?;
        let command = if args.len() > 3 {
            Command::parse(&as_strings(&args[3..])?)?
        } else {
            Command::parse(&["dc"])?
        };
        let project = Project::new(text, command)?;
        write_output(Some(path), |writer| project.write(writer))?;
        return Ok(0);
    }
    let mut tokens = vec![name];
    let mut output = None;
    let mut format = None;
    let mut rest = args[2..].iter();
    while let Some(value) = rest.next() {
        match value.to_str() {
            Some("--output") if output.is_none() => {
                output = Some(Path::new(rest.next().ok_or("missing output path")?))
            }
            Some("--format") if format.is_none() => {
                let value = rest
                    .next()
                    .and_then(|value| value.to_str())
                    .ok_or("missing or invalid format")?;
                format = Some(Format::parse(value)?);
            }
            Some("--output" | "--format") => return Err("duplicate export option".into()),
            Some(text) => tokens.push(text),
            None => return Err("command arguments must be valid Unicode".into()),
        }
    }
    let project = if name == "project-run" {
        if tokens.len() != 1 {
            return Err("project-run accepts only export options".into());
        }
        Project::read(input)?
    } else {
        Project::new(read_text(input)?, Command::parse(&tokens)?)?
    };
    let report = project.run(&Default::default())?;
    write_output(output, |writer| {
        report.write(writer, format.unwrap_or_else(|| report.default_format()))
    })?;
    Ok(report.exit_code())
}

fn as_strings(values: &[std::ffi::OsString]) -> electra::AppResult<Vec<&str>> {
    values
        .iter()
        .map(|value| {
            value
                .to_str()
                .ok_or_else(|| "command arguments must be valid Unicode".into())
        })
        .collect()
}
