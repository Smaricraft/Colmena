//! `colmena-hook`: `print-settings` for T2a. Other invocations exit 0 silently.

use std::env;
use std::io::{self, Write};
use std::path::PathBuf;
use std::process;

use colmena_claude_hooks::settings::{parse_events_arg, print_settings_json};

fn main() {
    let mut args = env::args().skip(1);
    match args.next().as_deref() {
        Some("print-settings") => {
            let events = parse_events_arg(args);
            let binary = env::current_exe().unwrap_or_else(|_| PathBuf::from("colmena-hook"));
            let json = print_settings_json(&binary, events.as_deref());
            let mut stdout = io::stdout();
            let _ = stdout.write_all(json.as_bytes());
            let _ = stdout.write_all(b"\n");
        }
        _ => {
            // T2b fills in the hook mode. Until then, read nothing and print nothing.
        }
    }
    process::exit(0);
}
