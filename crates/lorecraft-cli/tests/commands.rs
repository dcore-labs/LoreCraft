use lorecraft_core::characters::Character;
use lorecraft_core::graph::{GraphNode, NodeKind};
use lorecraft_core::{graph::LoreCraftProject, storage};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::atomic::{AtomicUsize, Ordering};

struct Fixture(PathBuf);

impl Fixture {
    fn new() -> Self {
        static SEQUENCE: AtomicUsize = AtomicUsize::new(0);
        let path = std::env::temp_dir().join(format!("lorecraft-cli-test-{}-{}", std::process::id(), SEQUENCE.fetch_add(1, Ordering::Relaxed)));
        fs::create_dir(&path).expect("create test directory");
        Self(path)
    }

    fn path(&self, name: &str) -> PathBuf {
        self.0.join(name)
    }

    fn project(&self) -> PathBuf {
        let mut project = LoreCraftProject::new_empty("Example");
        if let Some(scene) = project.nodes.iter_mut().find(|node| node.kind == NodeKind::Scene) {
            scene.content = "A quiet morning".into();
        }
        let chapter_id = project.alloc_id();
        project.nodes.push(GraphNode::new(chapter_id, NodeKind::Chapter, "Chapter One"));
        project.add_character(Character { name: "Alex".into(), ..Default::default() });
        let path = self.path("story.lorecraft");
        storage::save_project(&path, &project).expect("save fixture");
        path
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn cli(command: &str, path: &Path, options: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_lorecraft-cli")).arg(command).arg(path).args(options).output().expect("run CLI")
}

fn stdout(output: &Output) -> String {
    String::from_utf8(output.stdout.clone()).expect("UTF-8 stdout")
}

fn stderr(output: &Output) -> String {
    String::from_utf8(output.stderr.clone()).expect("UTF-8 stderr")
}

#[test]
fn validate_reports_valid_and_unrepaired_projects() {
    let fixture = Fixture::new();
    let path = fixture.project();
    let valid = cli("validate", &path, &["--json"]);
    assert!(valid.status.success());
    assert!(stdout(&valid).contains("\"valid\": true"));
    assert!(valid.stderr.is_empty());
    assert!(stdout(&cli("validate", &path, &[])).contains("valid"));

    let mut project = storage::read_project(&path).expect("read fixture");
    project.next_id = 0;
    project.nodes.push(project.nodes[0].clone());
    let invalid = fixture.path("invalid.lorecraft");
    storage::save_project(&invalid, &project).expect("save invalid fixture");
    let result = cli("validate", &invalid, &["--json"]);
    assert!(!result.status.success());
    let report = stdout(&result);
    assert!(report.contains("\"valid\": false"));
    assert!(report.contains("DuplicateNodeId"));
    assert!(report.contains("NextIdUnderflow"));
    assert!(stdout(&cli("validate", &invalid, &[])).contains("Duplicate node ID"));
}

#[test]
fn stats_reports_content_and_project_counts() {
    let fixture = Fixture::new();
    let path = fixture.project();
    let result = cli("stats", &path, &["--json"]);
    assert!(result.status.success());
    let report = stdout(&result);
    for expected in ["\"word_count\": 3", "\"character_count\": 1", "\"chapter_count\": 1", "\"Scene\": 1", "\"Chapter\": 1"] {
        assert!(report.contains(expected), "{report}");
    }
    assert!(stdout(&cli("stats", &path, &[])).contains("Words: 3"));
}

#[test]
fn exports_all_formats_to_stdout_and_replaces_output() {
    let fixture = Fixture::new();
    let path = fixture.project();
    for format in ["fountain", "json", "engine-json", "markdown", "txt"] {
        let result = cli("export", &path, &["--format", format]);
        assert!(result.status.success(), "{}", stderr(&result));
        assert!(stdout(&result).contains("A quiet morning"));
    }
    let output = fixture.path("output.md");
    fs::write(&output, "previous").expect("write previous output");
    let result = Command::new(env!("CARGO_BIN_EXE_lorecraft-cli"))
        .arg("export")
        .arg(&path)
        .args(["--format", "markdown", "--output"])
        .arg(&output)
        .output()
        .expect("run export");
    assert!(result.status.success(), "{}", stderr(&result));
    assert!(result.stdout.is_empty());
    assert!(fs::read_to_string(output).expect("read output").contains("# Project: Example"));
}

#[test]
fn invalid_inputs_fail_with_english_errors() {
    let fixture = Fixture::new();
    let missing = fixture.path("missing.lorecraft");
    let malformed = fixture.path("malformed.lorecraft");
    let future = fixture.path("future.lorecraft");
    fs::write(&malformed, "{").expect("write malformed fixture");
    fs::write(&future, r#"{"version":999}"#).expect("write future fixture");
    for command in ["validate", "stats", "export"] {
        let options: &[&str] = if command == "export" { &["--format", "txt"] } else { &[] };
        for path in [&missing, &malformed, &future] {
            let result = cli(command, path, options);
            assert!(!result.status.success());
            assert!(stderr(&result).starts_with("Error:"));
            assert!(result.stdout.is_empty());
        }
    }
    let path = fixture.project();
    let result = cli("export", &path, &["--format", "bad"]);
    assert!(!result.status.success());
    assert!(stderr(&result).contains("Invalid format"));
    let result = Command::new(env!("CARGO_BIN_EXE_lorecraft-cli"))
        .arg("export")
        .arg(path)
        .args(["--format", "txt", "--output"])
        .arg(fixture.path("missing").join("out.txt"))
        .output()
        .expect("run export");
    assert!(!result.status.success());
    assert!(stderr(&result).contains("output"));
}
