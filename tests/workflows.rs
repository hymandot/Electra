use std::{
    fs,
    path::{Path, PathBuf},
    process::{Command, Output},
    sync::atomic::{AtomicUsize, Ordering},
};

struct Workspace(PathBuf);

impl Workspace {
    fn new() -> Self {
        static INDEX: AtomicUsize = AtomicUsize::new(0);
        let base = std::env::temp_dir();
        loop {
            let path = base.join(format!(
                "electra-test-{}-{}",
                std::process::id(),
                INDEX.fetch_add(1, Ordering::Relaxed)
            ));
            match fs::create_dir(&path) {
                Ok(()) => return Self(path),
                Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {}
                Err(error) => panic!("{error}"),
            }
        }
    }

    fn run(&self, arguments: &[&str]) -> Output {
        Command::new(env!("CARGO_BIN_EXE_electra"))
            .args(arguments)
            .current_dir(&self.0)
            .output()
            .unwrap()
    }

    fn path(&self, path: &str) -> PathBuf {
        self.0.join(path)
    }

    fn install(&self, example: &str) -> PathBuf {
        let source = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("examples")
            .join(example);
        let target = self.path(example);
        fs::copy(source, &target).unwrap();
        target
    }
}

impl Drop for Workspace {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn stdout(output: &Output) -> &str {
    std::str::from_utf8(&output.stdout).unwrap()
}

fn success(output: &Output) {
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
}

#[test]
fn operating_point_projects_and_non_destructive_exports() {
    let ws = Workspace::new();
    ws.install("divider.cir");
    let dc = ws.run(&["dc", "divider.cir", "--trace", "v(out)"]);
    success(&dc);
    let values: Vec<_> = stdout(&dc).lines().collect();
    assert_eq!(values[0].trim_end(), "operating_point,v(out)");
    assert_eq!(
        values[1]
            .split(',')
            .nth(1)
            .unwrap()
            .trim()
            .parse::<f64>()
            .unwrap(),
        2.5
    );
    success(&ws.run(&[
        "project-save",
        "divider.cir",
        "shared project.electra",
        "ac",
        "20",
        "20k",
        "40",
        "--trace",
        "v(out)",
    ]));
    let project = ws.run(&[
        "project-run",
        "shared project.electra",
        "--format",
        "json",
        "--output",
        "response.json",
    ]);
    success(&project);
    let contents = fs::read_to_string(ws.path("response.json")).unwrap();
    assert!(contents.contains("\"axis_unit\":\"Hz\""));
    assert!(contents.contains("\"phase_deg\":"));
    let refused = ws.run(&["dc", "divider.cir", "--output", "response.json"]);
    assert_eq!(refused.status.code(), Some(2));
    assert_eq!(
        fs::read_to_string(ws.path("response.json")).unwrap(),
        contents
    );
    assert_eq!(fs::read_dir(&ws.0).unwrap().count(), 3);
}

#[test]
fn cli_transient_ac_and_sweep() {
    let ws = Workspace::new();
    ws.install("divider.cir");
    ws.install("rc-step.cir");
    ws.install("rlc-bandpass.cir");
    let sweep = ws.run(&[
        "sweep",
        "divider.cir",
        "V1",
        "0",
        "5",
        "11",
        "--trace",
        "v(out)",
    ]);
    success(&sweep);
    assert_eq!(stdout(&sweep).lines().count(), 12);
    let transient = ws.run(&["tran", "rc-step.cir", "10u", "2m", "--trace", "v(out)"]);
    success(&transient);
    assert_eq!(stdout(&transient).lines().count(), 202);
    let report = ws.run(&[
        "ac",
        "rlc-bandpass.cir",
        "100",
        "100k",
        "60",
        "log",
        "--format",
        "html",
        "--trace",
        "v(out)",
    ]);
    success(&report);
    assert!(stdout(&report).contains("<polyline"));
    assert!(stdout(&report).contains("log scale"));
}

#[test]
fn cli_all_tolerance_workflows_and_exit_codes() {
    let ws = Workspace::new();
    ws.install("divider.cir");
    let pass = ws.run(&["verify", "divider.cir", "v(out)", "2.37", "2.63"]);
    success(&pass);
    assert!(stdout(&pass).contains("\"verdict\":\"Pass\""));
    let fail = ws.run(&["verify", "divider.cir", "v(out)", "2.45", "2.55"]);
    assert_eq!(fail.status.code(), Some(3));
    let args = [
        "mc",
        "divider.cir",
        "v(out)",
        "2.37",
        "2.63",
        "1000",
        "1234",
    ];
    let first = ws.run(&args);
    assert_eq!(first.status.code(), Some(4));
    assert_eq!(first.stdout, ws.run(&args).stdout);
    assert!(stdout(&first).contains("\"inside\":1000"));
    let corners = ws.run(&[
        "corners",
        "divider.cir",
        "v(out)",
        "2.37",
        "2.63",
        "--format",
        "csv",
    ]);
    assert_eq!(corners.status.code(), Some(4));
    assert!(stdout(&corners).contains("statistics,attempted,4"));
    let sensitivity = ws.run(&["sensitivity", "divider.cir", "v(out)", "2.37", "2.63"]);
    assert_eq!(sensitivity.status.code(), Some(4));
    assert!(stdout(&sensitivity).contains("\"component\":\"r1\""));
}

#[test]
fn diagnoses_errors_limits_imported_content_and_escaping() {
    let ws = Workspace::new();
    fs::write(ws.path("contradict.cir"), "V1 a 0 1\nV2 a 0 2\n").unwrap();
    let diagnose = ws.run(&["diagnose", "contradict.cir"]);
    assert_eq!(diagnose.status.code(), Some(3));
    assert!(stdout(&diagnose).contains("ContradictorySource"));
    let singular = ws.run(&["dc", "contradict.cir", "--output", "missing.json"]);
    assert_eq!(singular.status.code(), Some(2));
    assert!(!ws.path("missing.json").exists());
    fs::write(ws.path("bad.cir"), ".include command.sh").unwrap();
    let bad = ws.run(&["dc", "bad.cir"]);
    assert_eq!(bad.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&bad.stderr).contains("unsupported directive"));
    fs::write(ws.path("bad.cir"), vec![0xff]).unwrap();
    assert_eq!(ws.run(&["dc", "bad.cir"]).status.code(), Some(2));
    fs::write(ws.path("bad.cir"), vec![b' '; 262145]).unwrap();
    assert_eq!(ws.run(&["dc", "bad.cir"]).status.code(), Some(2));
    fs::write(ws.path("bad.electra"), "ELECTRA-PROJECT 2\ndc\nV1 a 0 1").unwrap();
    assert_eq!(
        ws.run(&["project-run", "bad.electra"]).status.code(),
        Some(2)
    );
    fs::write(
        ws.path("title.cir"),
        ".title <script>x</script> \"A\" & B\nV1 a 0 1",
    )
    .unwrap();
    let html = ws.run(&["dc", "title.cir", "--format", "html"]);
    success(&html);
    assert!(stdout(&html).contains("&lt;script&gt;x&lt;/script&gt;"));
    assert!(!stdout(&html).contains("<script>"));
    let json = ws.run(&["dc", "title.cir", "--format", "json"]);
    success(&json);
    assert!(stdout(&json).contains("\\\"A\\\""));
}
