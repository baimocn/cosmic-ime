use cosmic_ime_common::clipboard;
use std::env;
use std::io::{self, Read};
use std::process::{Command, ExitCode};
use std::thread;
use std::time::Duration;

fn main() -> ExitCode {
    let args: Vec<String> = env::args().collect();
    if args.get(1).map(|s| s.as_str()) == Some("--store") {
        let mut buf = String::new();
        if io::stdin().read_to_string(&mut buf).is_ok() {
            let _ = clipboard::push_clip(&buf);
        }
        return ExitCode::SUCCESS;
    }

    let self_exe = env::current_exe().unwrap_or_else(|_| "cosmic-ime-daemon".into());
    loop {
        let status = Command::new("wl-paste")
            .args([
                "--type",
                "text/plain;charset=utf-8",
                "--watch",
                &self_exe.to_string_lossy(),
                "--store",
            ])
            .status();
        match status {
            Ok(_) => thread::sleep(Duration::from_secs(2)),
            Err(e) => {
                eprintln!("cosmic-ime-daemon: failed to run wl-paste: {}", e);
                thread::sleep(Duration::from_secs(5));
            }
        }
    }
}
