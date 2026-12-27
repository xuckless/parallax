//! A program the dev loop runs beside itself: its lines come as events, and it ends with everything it started.

use std::io::{BufRead, BufReader, Read};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::Sender;

use super::Event;
use crate::cargo::spawn_error;
use crate::error::CliError;

/// A running program. Dropping it ends it.
pub struct Process {
    pub id: u32,
    child: Child,
}

impl Process {
    /// Starts `cmd` in a process group of its own, so that ending it ends what it started. What it prints, on either
    /// output, comes as [`Event::Line`], and its end as [`Event::Ended`].
    pub fn start(
        cmd: &mut Command,
        fix: &'static str,
        events: &Sender<Event>,
    ) -> Result<Self, CliError> {
        cmd.stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        #[cfg(unix)]
        std::os::unix::process::CommandExt::process_group(cmd, 0);
        let mut child = cmd
            .spawn()
            .map_err(|source| spawn_error(cmd, fix, source))?;
        let id = child.id();
        let outputs = [
            child
                .stdout
                .take()
                .map(|out| Box::new(out) as Box<dyn Read + Send>),
            child
                .stderr
                .take()
                .map(|err| Box::new(err) as Box<dyn Read + Send>),
        ];
        let relays: Vec<_> = outputs
            .into_iter()
            .flatten()
            .map(|output| {
                let events = events.clone();
                std::thread::spawn(move || relay(id, output, &events))
            })
            .collect();
        let events = events.clone();
        // Both outputs closed: the program and all it started are done with them.
        std::thread::spawn(move || {
            for relay in relays {
                let _ = relay.join();
            }
            let _ = events.send(Event::Ended { process: id });
        });
        Ok(Self { id, child })
    }

    /// Whether it ended well; called once [`Event::Ended`] came.
    pub fn succeeded(&mut self) -> bool {
        self.child.wait().is_ok_and(|status| status.success())
    }
}

/// Sends `output` line by line.
fn relay(process: u32, output: impl Read, events: &Sender<Event>) {
    let mut output = BufReader::new(output);
    let mut line = Vec::new();
    while output
        .read_until(b'\n', &mut line)
        .is_ok_and(|read| read > 0)
    {
        let text = String::from_utf8_lossy(&line).trim_end().to_owned();
        if events.send(Event::Line { process, text }).is_err() {
            return;
        }
        line.clear();
    }
}

impl Drop for Process {
    fn drop(&mut self) {
        if let Ok(Some(_)) = self.child.try_wait() {
            return;
        }
        end(self.id);
        let _ = self.child.wait();
    }
}

/// Asks the group to end and gives it a moment, then makes it: dx ends its app when asked.
#[cfg(unix)]
fn end(id: u32) {
    let Ok(group) = libc::pid_t::try_from(id) else {
        return;
    };
    // SAFETY: signals the process group `Process::start` made, whose leader has not been waited for, so its id is still
    // its own. `kill` touches no memory of ours.
    let signal = |signal| unsafe { libc::kill(-group, signal) } == 0;
    signal(libc::SIGTERM);
    for _ in 0..20 {
        std::thread::sleep(std::time::Duration::from_millis(50));
        if !signal(0) {
            return;
        }
    }
    signal(libc::SIGKILL);
}

#[cfg(not(unix))]
fn end(id: u32) {
    // /T: and what it started.
    let _ = Command::new("taskkill")
        .args(["/T", "/F", "/PID", &id.to_string()])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();
}
