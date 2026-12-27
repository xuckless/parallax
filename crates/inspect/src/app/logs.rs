//! The last log lines. `log` takes one logger for the whole process, so the lines are kept in a static: the one place
//! a logger can put them where a request finds them.

use std::collections::VecDeque;
use std::sync::{Mutex, OnceLock, PoisonError};

use log::{LevelFilter, Log, Metadata, Record, SetLoggerError};

use crate::protocol::{Failure, LogLine};

/// How many lines are kept.
const KEPT: usize = 1000;

/// The kept lines, once [`keep_logs`] installed the logger that fills it.
static LINES: OnceLock<Mutex<VecDeque<LogLine>>> = OnceLock::new();

/// Installs `logger` as the process's, as `log::set_boxed_logger` does, and keeps the last lines it takes for
/// `cargo parallax inspect logs`. The facade's `parallax::set_logger` calls it.
pub fn keep_logs(logger: Box<dyn Log>, level: LevelFilter) -> Result<(), SetLoggerError> {
    log::set_boxed_logger(Box::new(Keep(logger)))?;
    LINES.get_or_init(Mutex::default);
    log::set_max_level(level);
    Ok(())
}

struct Keep(Box<dyn Log>);

impl Log for Keep {
    fn enabled(&self, metadata: &Metadata) -> bool {
        self.0.enabled(metadata)
    }

    fn log(&self, record: &Record) {
        if !self.enabled(record.metadata()) {
            return;
        }
        if let Some(lines) = LINES.get() {
            let mut lines = lines.lock().unwrap_or_else(PoisonError::into_inner);
            if lines.len() == KEPT {
                lines.pop_front();
            }
            lines.push_back(LogLine {
                level: record.level().to_string(),
                target: record.target().to_owned(),
                message: record.args().to_string(),
            });
        }
        self.0.log(record);
    }

    fn flush(&self) {
        self.0.flush();
    }
}

/// Where the log is when it is not kept here, by target. To add a target: a row.
const ELSEWHERE: &str = cfg_select! {
    target_os = "android" => "read it with `adb logcat -s parallax`",
    target_family = "wasm" => "read it in the browser's console",
    _ => "the app installs its logger itself; let it call `parallax::set_logger` in its place, or read the terminal it \
          runs in",
};

/// The last `count` lines, oldest first.
pub(super) fn last(count: usize) -> Result<Vec<LogLine>, Failure> {
    let Some(lines) = LINES.get() else {
        return Err(Failure::NotAvailable {
            what: "the log".into(),
            reason: ELSEWHERE.into(),
        });
    };
    let lines = lines.lock().unwrap_or_else(PoisonError::into_inner);
    Ok(lines
        .iter()
        .skip(lines.len().saturating_sub(count))
        .cloned()
        .collect())
}
