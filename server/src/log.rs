//! The log, on the console and in memory for a report.

use std::collections::VecDeque;
use std::io;
use std::sync::{Mutex, MutexGuard};

use tracing_subscriber::filter::{LevelFilter, Targets};
use tracing_subscriber::fmt::layer;
use tracing_subscriber::layer::SubscriberExt;
use tracing_subscriber::util::SubscriberInitExt;

/// How many lines are kept for a report.
const KEPT: usize = 500;

static LINES: Mutex<VecDeque<String>> = Mutex::new(VecDeque::new());

pub fn start() {
    // The library for FinTS reports every step of a dialog.
    let level = Targets::new().with_default(LevelFilter::INFO).with_target("fints_client", LevelFilter::WARN);
    let kept = layer().with_target(false).with_ansi(false).with_writer(|| Keeper);
    tracing_subscriber::registry().with(layer().with_target(false)).with(kept).with(level).init();
}

/// The latest lines, oldest first.
pub fn latest() -> String {
    lines().iter().map(String::as_str).collect()
}

fn lines() -> MutexGuard<'static, VecDeque<String>> {
    LINES.lock().unwrap_or_else(|e| e.into_inner())
}

/// Gets one whole line at a time.
struct Keeper;

impl io::Write for Keeper {
    fn write(&mut self, line: &[u8]) -> io::Result<usize> {
        let mut lines = lines();
        if lines.len() == KEPT {
            lines.pop_front();
        }
        lines.push_back(String::from_utf8_lossy(line).into_owned());
        Ok(line.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}
