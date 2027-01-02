use std::process::{Command, ExitCode};

fn main() -> ExitCode {
    match Command::new("node")
        .arg(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/apps/gpui/scripts/run-gpui.mjs"
        ))
        .arg("run")
        .args(std::env::args_os().skip(1))
        .status()
    {
        Ok(status) => ExitCode::from(
            status
                .code()
                .and_then(|code| u8::try_from(code).ok())
                .unwrap_or(1),
        ),
        Err(error) => {
            eprintln!("Failed to start GPUI: {error}");
            ExitCode::FAILURE
        }
    }
}
