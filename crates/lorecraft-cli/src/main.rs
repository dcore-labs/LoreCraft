use lorecraft_core::{export::generate_export_text, reports, storage};
use std::ffi::OsString;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

const USAGE: &str = "Usage:
  lorecraft-cli validate <file.lorecraft> [--json]
  lorecraft-cli stats <file.lorecraft> [--json]
  lorecraft-cli export <file.lorecraft> --format <fountain|json|engine-json|markdown|txt> [--output <path>]

Stats count words in node content and characters in the project character list.";

#[derive(Debug, PartialEq, Eq)]
enum Command {
    Validate { path: PathBuf, json: bool },
    Stats { path: PathBuf, json: bool },
    Export { path: PathBuf, format: String, output: Option<PathBuf> },
    Help,
}

fn parse_args(args: impl IntoIterator<Item = OsString>) -> Result<Command, String> {
    let mut args = args.into_iter();
    let command = args.next().ok_or("Missing command")?;
    if command == "--help" || command == "-h" {
        return if args.next().is_none() { Ok(Command::Help) } else { Err("Unexpected arguments after help".into()) };
    }
    let command = command.to_str().ok_or("Invalid command")?;
    if !matches!(command, "validate" | "stats" | "export") {
        return Err(format!("Unknown command: {command}"));
    }
    let path = PathBuf::from(args.next().ok_or("Missing project file")?);
    if path.as_os_str().to_string_lossy().starts_with("--") {
        return Err("Missing project file".into());
    }
    if command != "export" {
        let json = match args.next() {
            None => false,
            Some(flag) if flag == "--json" => true,
            Some(flag) => return Err(format!("Unknown option: {}", flag.to_string_lossy())),
        };
        if args.next().is_some() {
            return Err("Unexpected arguments".into());
        }
        return Ok(if command == "validate" { Command::Validate { path, json } } else { Command::Stats { path, json } });
    }
    let mut format = None;
    let mut output = None;
    while let Some(flag) = args.next() {
        match flag.to_str() {
            Some("--format") if format.is_none() => {
                let value = args.next().ok_or("Missing --format value")?;
                let value = value.to_str().ok_or("Invalid format")?;
                if !matches!(value, "fountain" | "json" | "engine-json" | "markdown" | "txt") {
                    return Err(format!("Invalid format: {value}"));
                }
                format = Some(value.to_owned());
            }
            Some("--output") if output.is_none() => {
                let value = args.next().ok_or("Missing --output path")?;
                if value.to_string_lossy().starts_with("--") {
                    return Err("Missing --output path".into());
                }
                output = Some(PathBuf::from(value));
            }
            _ => return Err(format!("Unknown or repeated option: {}", flag.to_string_lossy())),
        }
    }
    Ok(Command::Export { path, format: format.ok_or("Missing --format")?, output })
}

fn print_output(text: &str) -> Result<(), String> {
    let mut stdout = io::stdout().lock();
    stdout
        .write_all(text.as_bytes())
        .and_then(|()| if text.ends_with('\n') { Ok(()) } else { stdout.write_all(b"\n") })
        .map_err(|error| format!("Output failed: {error}"))
}

fn validate_export_output_path(input: &Path, output: &Path) -> Result<(), String> {
    let same_file = match (input.canonicalize(), output.canonicalize()) {
        (Ok(input_path), Ok(output_path)) => input_path == output_path,
        _ => false,
    };
    if same_file {
        return Err(format!("Refusing to overwrite the input project file with export output: {}", output.display()));
    }
    let is_lorecraft = |path: &Path| path.extension().and_then(|value| value.to_str()).is_some_and(|value| value.eq_ignore_ascii_case("lorecraft"));
    let existing_lorecraft = |path: &Path| is_lorecraft(path) && path.is_file();
    if existing_lorecraft(output) || output.canonicalize().ok().is_some_and(|canonical| existing_lorecraft(&canonical)) {
        return Err(format!("Refusing to overwrite an existing .lorecraft file: {}", output.display()));
    }
    Ok(())
}

fn run(command: Command) -> Result<bool, String> {
    match command {
        Command::Help => print_output(USAGE)?,
        Command::Validate { path, json } => {
            let project = storage::read_project(&path)?;
            let diagnostics = project.validate();
            if json {
                print_output(&reports::validation_json(&diagnostics)?)?;
            } else if diagnostics.is_empty() {
                print_output("Project is valid.")?;
            } else {
                let messages = diagnostics.iter().map(ToString::to_string).collect::<Vec<_>>().join("\n");
                print_output(&messages)?;
            }
            return Ok(diagnostics.is_empty());
        }
        Command::Stats { path, json } => {
            let project = storage::read_project(&path)?;
            let stats = reports::ProjectStats::from_project(&project);
            if json {
                print_output(&stats.to_json()?)?;
            } else {
                let mut lines = vec![
                    format!("Words: {}", stats.word_count),
                    format!("Characters: {}", stats.character_count),
                    format!("Chapters: {}", stats.chapter_count),
                    "Nodes by kind:".to_owned(),
                ];
                lines.extend(stats.nodes_by_kind.iter().map(|(kind, count)| format!("  {}: {count}", kind.english_name())));
                print_output(&lines.join("\n"))?;
            }
        }
        Command::Export { path, format, output } => {
            if let Some(output) = output.as_deref() {
                validate_export_output_path(&path, output)?;
            }
            let project = storage::read_project(&path)?;
            let extension = if format == "markdown" { "md" } else { &format };
            let text = generate_export_text(&project, extension).ok_or("Export generation failed")?;
            if let Some(output) = output {
                storage::write_output_atomic(&output, text.as_bytes())?;
            } else {
                print_output(&text)?;
            }
        }
    }
    Ok(true)
}

fn main() -> ExitCode {
    let command = match parse_args(std::env::args_os().skip(1)) {
        Ok(command) => command,
        Err(error) => {
            eprintln!("Error: {error}\n{USAGE}");
            return ExitCode::from(2);
        }
    };
    match run(command) {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::from(1),
        Err(error) => {
            eprintln!("Error: {error}");
            ExitCode::from(1)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(args: &[&str]) -> Result<Command, String> {
        parse_args(args.iter().map(OsString::from))
    }

    #[test]
    fn parses_commands_and_options() {
        assert!(matches!(parse(&["validate", "story", "--json"]), Ok(Command::Validate { json: true, .. })));
        assert!(matches!(parse(&["stats", "story"]), Ok(Command::Stats { json: false, .. })));
        assert!(matches!(parse(&["export", "story", "--output", "out", "--format", "markdown"]), Ok(Command::Export { output: Some(_), .. })));
    }

    #[test]
    fn rejects_missing_invalid_and_repeated_options() {
        for args in [
            vec![],
            vec!["validate"],
            vec!["stats", "story", "--json", "--json"],
            vec!["export", "story"],
            vec!["export", "story", "--format", "bad"],
            vec!["export", "story", "--format", "txt", "--output"],
            vec!["export", "story", "--format", "txt", "--format", "json"],
        ] {
            assert!(parse(&args).is_err(), "{args:?}");
        }
    }

    fn temp_dir(name: &str) -> PathBuf {
        let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|value| value.as_nanos()).unwrap_or(0);
        let directory = std::env::temp_dir().join(format!("lorecraft_cli_{name}_{}_{}", std::process::id(), stamp));
        std::fs::create_dir_all(&directory).unwrap();
        directory
    }

    #[test]
    fn export_output_rejects_project_file_and_preserves_source() {
        let root = temp_dir("export_guard");
        let source = root.join("story.lorecraft");
        let project = lorecraft_core::graph::LoreCraftProject::new_empty("Story");
        storage::save_project(&source, &project).unwrap();
        let original = std::fs::read(&source).unwrap();

        for output in [source.clone(), root.join(".").join("story.lorecraft")] {
            let result = run(Command::Export { path: source.clone(), format: "json".into(), output: Some(output) });
            assert!(result.is_err());
            assert_eq!(std::fs::read(&source).unwrap(), original);
        }

        let other = root.join("other.lorecraft");
        storage::save_project(&other, &project).unwrap();
        let other_before = std::fs::read(&other).unwrap();
        let result = run(Command::Export { path: source.clone(), format: "json".into(), output: Some(other.clone()) });
        assert!(result.is_err());
        assert_eq!(std::fs::read(&other).unwrap(), other_before);
        assert_eq!(std::fs::read(&source).unwrap(), original);

        let export_path = root.join("story.json");
        assert!(run(Command::Export { path: source.clone(), format: "json".into(), output: Some(export_path.clone()) }).unwrap());
        assert!(export_path.is_file());
        assert_eq!(std::fs::read(&source).unwrap(), original);
        std::fs::remove_dir_all(root).unwrap();
    }
}
