use lorecraft_mcp::AccessMode;
use std::io::{self, BufRead, Write};
use std::path::PathBuf;
use std::process::ExitCode;

fn serve(mode: AccessMode, root_dir: Option<PathBuf>) -> io::Result<()> {
    let stdin = io::stdin();
    let mut stdout = io::stdout().lock();
    let state = lorecraft_mcp::ServerState::new(mode, root_dir);
    for line in stdin.lock().lines() {
        let line = line?;
        if let Some(response) = state.handle_line(&line) {
            serde_json::to_writer(&mut stdout, &response)?;
            stdout.write_all(b"\n")?;
            stdout.flush()?;
        }
    }
    Ok(())
}

fn parse_args() -> Result<(AccessMode, Option<PathBuf>), String> {
    let mut mode = AccessMode::default();
    let mut root_dir = None;
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        if arg == "--mode" {
            let value = args.next().ok_or("Missing value for --mode")?;
            mode = AccessMode::parse(&value)?;
        } else if let Some(value) = arg.strip_prefix("--mode=") {
            mode = AccessMode::parse(value)?;
        } else if arg == "--root" {
            let value = args.next().ok_or("Missing value for --root")?;
            let path = PathBuf::from(value);
            let canonical = std::fs::canonicalize(&path).map_err(|e| format!("Invalid root directory '{path:?}': {e}"))?;
            if !canonical.is_dir() {
                return Err(format!("Root path is not a directory: {canonical:?}"));
            }
            root_dir = Some(canonical);
        } else if let Some(value) = arg.strip_prefix("--root=") {
            let path = PathBuf::from(value);
            let canonical = std::fs::canonicalize(&path).map_err(|e| format!("Invalid root directory '{path:?}': {e}"))?;
            if !canonical.is_dir() {
                return Err(format!("Root path is not a directory: {canonical:?}"));
            }
            root_dir = Some(canonical);
        } else {
            return Err(format!("Unknown argument: {arg}"));
        }
    }
    if mode != AccessMode::ReadOnly && root_dir.is_none() {
        return Err(format!("Mode '{}' requires an explicit --root <dir> because it can modify project files", mode.as_str()));
    }
    Ok((mode, root_dir))
}

fn main() -> ExitCode {
    let (mode, root_dir) = match parse_args() {
        Ok(res) => res,
        Err(error) => {
            eprintln!("{error}");
            return ExitCode::FAILURE;
        }
    };
    match serve(mode, root_dir) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("MCP transport failed: {error}");
            ExitCode::FAILURE
        }
    }
}
