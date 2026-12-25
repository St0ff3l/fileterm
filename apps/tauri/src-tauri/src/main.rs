#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

#[cfg(target_os = "macos")]
fn set_macos_process_name() {
    use objc2_foundation::{NSProcessInfo, NSString};

    NSProcessInfo::processInfo().setProcessName(&NSString::from_str("FileTerm"));
}

fn main() {
    #[cfg(target_os = "windows")]
    if std::env::args_os()
        .nth(1)
        .is_some_and(|arg| arg == "--fileterm-scheduler-diagnostic")
    {
        fileterm_lib::services::logging::run_scheduler_helper();
        return;
    }
    #[cfg(target_os = "windows")]
    if std::env::args_os()
        .nth(1)
        .is_some_and(|arg| arg == "--fileterm-portable-update")
    {
        if fileterm_lib::services::updates::portable::run_helper().is_err() {
            std::process::exit(1);
        }
        return;
    }
    #[cfg(target_os = "windows")]
    match fileterm_lib::services::updates::portable::forwarded_exit_code() {
        Ok(Some(code)) => std::process::exit(code),
        Ok(None) => {}
        Err(error) => {
            eprintln!("FileTerm Portable: {error}");
            std::process::exit(1);
        }
    }
    #[cfg(target_os = "windows")]
    fileterm_lib::services::updates::portable::cleanup_completed();
    let arguments = std::env::args().collect::<Vec<_>>();
    if arguments.get(1).is_some_and(|argument| argument == "mcp") {
        if let Err(error) = fileterm_lib::run_mcp_stdio(&arguments[2..]) {
            eprintln!("FileTerm MCP failed: {error}");
            std::process::exit(1);
        }
        return;
    }
    if arguments.get(1).is_some() {
        if let Err(error) = fileterm_lib::run_cli(&arguments[1..]) {
            eprintln!("FileTerm CLI failed: {error}");
            std::process::exit(1);
        }
        return;
    }
    #[cfg(target_os = "windows")]
    match fileterm_lib::services::updates::portable::activate_current_version() {
        Ok(true) => return,
        Ok(false) => {}
        Err(error) => eprintln!("FileTerm Portable: {error}"),
    }
    #[cfg(target_os = "macos")]
    set_macos_process_name();
    #[cfg(target_os = "linux")]
    fileterm_lib::linux_rendering::apply_before_startup();
    fileterm_lib::run()
}
