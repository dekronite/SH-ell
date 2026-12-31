//! Child processes.

use std::io::{BufRead, BufReader};
use std::os::unix::process::CommandExt;
use std::process::{Command, Stdio};

/// Starts a program and forgets it, reaping it when it ends.
pub fn run<S: AsRef<str>>(argv: &[S]) {
    let Some((program, args)) = argv.split_first() else { return };
    let child = Command::new(program.as_ref())
        .args(args.iter().map(|a| a.as_ref()))
        .stdin(Stdio::null())
        .spawn();
    match child {
        Ok(mut child) => {
            std::thread::spawn(move || child.wait());
        }
        Err(e) => eprintln!("sh-ell: cannot run {}: {e}", program.as_ref()),
    }
}

/// Makes a long-running child end when the shell does.
pub fn tie(command: &mut Command) {
    // SAFETY: prctl is async-signal-safe. The signal follows the spawning
    // thread, so callers spawn from a thread that lives as long as the child.
    unsafe {
        command.pre_exec(|| {
            libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGTERM);
            Ok(())
        });
    }
}

/// Hands each line a program prints to `on_line`, until it exits.
/// Call from a thread of its own.
pub fn lines(mut command: Command, mut on_line: impl FnMut(String)) -> bool {
    tie(&mut command);
    let Ok(mut child) = command.stdin(Stdio::null()).stdout(Stdio::piped()).spawn() else {
        return false;
    };
    if let Some(out) = child.stdout.take() {
        for line in BufReader::new(out).lines().map_while(Result::ok) {
            on_line(line);
        }
    }
    child.wait().is_ok_and(|s| s.success())
}
