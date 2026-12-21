use lorecraft_mcp::AccessMode;
use std::io::{self, BufRead, Write};
use std::process::ExitCode;

fn serve(mode: AccessMode) -> io::Result<()> {
    let stdin = io::stdin();
    let mut stdout = io::stdout().lock();
    for line in stdin.lock().lines() {
        let line = line?;
        if let Some(response) = lorecraft_mcp::handle_line_with_mode(&line, mode) {
            serde_json::to_writer(&mut stdout, &response)?;
            stdout.write_all(b"\n")?;
            stdout.flush()?;
        }
    }
    Ok(())
}

fn parse_args() -> Result<AccessMode, String> {
    let mut mode = AccessMode::default();
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        if arg == "--mode" {
            let value = args.next().ok_or("Missing value for --mode")?;
            mode = AccessMode::parse(&value)?;
        } else if let Some(value) = arg.strip_prefix("--mode=") {
            mode = AccessMode::parse(value)?;
        } else {
            return Err(format!("Unknown argument: {arg}"));
        }
    }
    Ok(mode)
}

fn main() -> ExitCode {
    let mode = match parse_args() {
        Ok(mode) => mode,
        Err(error) => {
            eprintln!("{error}");
            return ExitCode::FAILURE;
        }
    };
    match serve(mode) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("MCP transport failed: {error}");
            ExitCode::FAILURE
        }
    }
}
