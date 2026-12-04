use electra::{AppResult, Command, Format, Plot, Project, Report, plot, read_text, write_file};
use electra_core::Control;
use std::{
    path::{Path, PathBuf},
    sync::{
        Arc,
        mpsc::{self, Receiver, TryRecvError},
    },
    thread,
};

pub const COMMAND_HINT: &str = "dc · sweep V1 0 5 51 · ac 10 100k 201 · tran 10u 5m · diagnose\n     verify, corners, sensitivity: v(out) 2.37 2.63 · mc: add sample count and seed";

pub const EXAMPLE: &str = include_str!("../../examples/divider.cir");
pub const MAX_INPUT: usize = electra_core::Limits::MAX_INPUT_BYTES;

pub struct Session {
    job: Option<(Control, Receiver<AppResult<Report>>)>,
    pub report: Option<Arc<Report>>,
    export_job: Option<Receiver<AppResult<()>>>,
    pub trace: usize,
    pub phase: bool,
}

impl Session {
    pub fn new() -> Self {
        Self {
            job: None,
            report: None,
            export_job: None,
            trace: 0,
            phase: false,
        }
    }

    pub fn start(&mut self, netlist: String, command: &str) -> AppResult<()> {
        if self.job.is_some() {
            return Err("an analysis is already running".into());
        }
        let project = project(netlist, command)?;
        let control = Control::default();
        let worker_control = control.clone();
        let (sender, receiver) = mpsc::sync_channel(1);
        thread::Builder::new()
            .name("electra-analysis".into())
            .spawn(move || {
                let _ = sender.send(project.run(&worker_control));
            })?;
        self.job = Some((control, receiver));
        self.report = None;
        Ok(())
    }

    pub fn cancel(&self) {
        if let Some((control, _)) = &self.job {
            control.cancel();
        }
    }

    pub fn busy(&self) -> bool {
        self.job.is_some()
    }

    pub fn poll(&mut self) -> Option<String> {
        let (_, receiver) = self.job.as_ref()?;
        let outcome = match receiver.try_recv() {
            Ok(outcome) => outcome,
            Err(TryRecvError::Disconnected) => Err("analysis worker disconnected".into()),
            Err(TryRecvError::Empty) => return None,
        };
        self.job = None;
        match outcome {
            Ok(report) => {
                let message = match report.exit_code() {
                    3 => "Finished · findings or constraint violation",
                    4 => "Finished · constraint indeterminate",
                    _ => "Finished",
                };
                self.trace = 0;
                self.phase = false;
                self.report = Some(Arc::new(report));
                Some(message.into())
            }
            Err(error) => Some(error.to_string()),
        }
    }

    pub fn begin_export(&mut self, path: PathBuf) -> AppResult<()> {
        if self.export_job.is_some() {
            return Err("an export is already running".into());
        }
        let report = self
            .report
            .clone()
            .ok_or("run an analysis before exporting")?;
        let (sender, receiver) = mpsc::sync_channel(1);
        thread::Builder::new()
            .name("electra-export".into())
            .spawn(move || {
                let _ = sender.send(export(&path, &report));
            })?;
        self.export_job = Some(receiver);
        Ok(())
    }

    pub fn exporting(&self) -> bool {
        self.export_job.is_some()
    }

    pub fn poll_export(&mut self) -> Option<String> {
        let receiver = self.export_job.as_ref()?;
        let result = match receiver.try_recv() {
            Ok(result) => result,
            Err(TryRecvError::Disconnected) => Err("export worker disconnected".into()),
            Err(TryRecvError::Empty) => return None,
        };
        self.export_job = None;
        Some(result.map_or_else(|error| error.to_string(), |()| "Results exported".into()))
    }

    pub fn plot(&self, budget: usize) -> Option<(Plot, &str, &str, &str, &str)> {
        let result = self.report.as_ref()?.simulation()?;
        let trace = result.traces.get(self.trace)?;
        let projection = if result.complex && self.phase {
            "phase"
        } else if result.complex {
            "mag"
        } else {
            "real"
        };
        let unit = if self.phase && result.complex {
            "°"
        } else {
            trace.unit
        };
        Some((
            plot(result, self.trace, projection, budget)?,
            trace.label.as_str(),
            unit,
            result.axis_label,
            result.axis_unit,
        ))
    }

    pub fn next_trace(&mut self, reverse: bool) {
        if let Some(result) = self.report.as_ref().and_then(|report| report.simulation()) {
            let len = result.traces.len();
            if len > 0 {
                self.trace = (self.trace + if reverse { len - 1 } else { 1 }) % len;
            }
        }
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        self.cancel();
    }
}

pub fn open(path: &Path) -> AppResult<(String, String)> {
    if path
        .extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("electra"))
    {
        let project = Project::read(path)?;
        Ok((project.netlist, project.command.text()))
    } else {
        Ok((read_text(path)?, "dc".into()))
    }
}

pub fn project(netlist: String, command: &str) -> AppResult<Project> {
    if netlist.contains('\0') || command.contains('\0') {
        return Err("null character in project input".into());
    }
    let tokens: Vec<_> = command.split_ascii_whitespace().collect();
    Project::new(netlist, Command::parse(&tokens)?)
}

pub fn save(path: &Path, netlist: String, command: &str) -> AppResult<()> {
    let project = project(netlist, command)?;
    write_file(path, true, |writer| project.write(writer))?;
    Ok(())
}

pub fn export(path: &Path, report: &Report) -> AppResult<()> {
    let format = path
        .extension()
        .and_then(|ext| ext.to_str())
        .ok_or("choose a .csv, .json or .html file")?;
    let format = Format::parse(&format.to_ascii_lowercase())?;
    write_file(path, true, |writer| report.write(writer, format))?;
    Ok(())
}
