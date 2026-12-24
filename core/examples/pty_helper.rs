//! Test-only helper program for `tests/pty.rs`. Cargo builds it with the
//! crate's tests; it is never shipped. The first argument picks what it does.

use std::io::{BufRead, Write};
use std::time::Duration;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let arg = |i: usize| args.get(i).map(String::as_str).unwrap_or("");
    let out = std::io::stdout();
    let mut out = out.lock();
    match arg(0) {
        // `info VAR`: working directory and one variable.
        "info" => {
            let cwd = std::env::current_dir().unwrap();
            let _ = writeln!(out, "CWD=[{}]", cwd.display());
            let _ = writeln!(out, "VAR=[{}]", std::env::var(arg(1)).unwrap_or_default());
        }
        // `echo`: prints each input line back until it reads `quit`.
        "echo" => {
            let _ = writeln!(out, "READY");
            let _ = out.flush();
            for line in std::io::stdin().lock().lines() {
                let line = line.unwrap_or_default();
                let line = line.trim_end_matches(['\r', '\n']);
                if line == "quit" {
                    break;
                }
                let _ = writeln!(out, "ECHO:{line}");
                let _ = out.flush();
            }
        }
        // `lines N`: N numbered lines, then exits at once.
        "lines" => {
            for i in 1..=arg(1).parse::<u32>().unwrap_or(0) {
                let _ = writeln!(out, "LINE{i:04};");
            }
        }
        // `count N MS`: N tokens, a pause between them.
        "count" => {
            let pause = Duration::from_millis(arg(2).parse().unwrap_or(0));
            for i in 0..arg(1).parse::<u32>().unwrap_or(0) {
                let _ = writeln!(out, "TOK{i};");
                let _ = out.flush();
                std::thread::sleep(pause);
            }
        }
        // `print TEXT [CODE [SLEEP_MS]]`: prints, sleeps, exits with CODE.
        "print" => {
            let _ = writeln!(out, "{}", arg(1));
            let _ = out.flush();
            std::thread::sleep(Duration::from_millis(arg(3).parse().unwrap_or(0)));
            drop(out);
            std::process::exit(arg(2).parse().unwrap_or(0));
        }
        // `pid [spawn]`: prints its pid, optionally starts a sleeping child
        // and prints its pid too, then sleeps for a minute.
        "pid" => {
            let _ = writeln!(out, "PID={};", std::process::id());
            let mut child = None;
            if arg(1) == "spawn" {
                let c = std::process::Command::new(std::env::current_exe().unwrap())
                    .args(["pid"])
                    .spawn()
                    .unwrap();
                let _ = writeln!(out, "CHILD={};", c.id());
                child = Some(c);
            }
            let _ = out.flush();
            std::thread::sleep(Duration::from_secs(60));
            if let Some(mut c) = child {
                let _ = c.wait();
            }
        }
        _ => {
            let _ = writeln!(out, "unknown mode");
            drop(out);
            std::process::exit(2);
        }
    }
}
