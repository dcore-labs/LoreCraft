use lorecraft_core::{export::generate_export_text, reports, storage};
use std::ffi::OsString;
use std::io::{self, Write};
use std::path::PathBuf;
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
}
