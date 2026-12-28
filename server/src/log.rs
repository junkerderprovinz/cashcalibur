//! The log, on the console and in memory for a report.

use std::collections::VecDeque;
use std::io;
use std::sync::{Mutex, MutexGuard};

use tracing::Subscriber;
use tracing_subscriber::Layer;
use tracing_subscriber::filter::{LevelFilter, Targets};
use tracing_subscriber::fmt::{MakeWriter, layer};
use tracing_subscriber::layer::SubscriberExt;
use tracing_subscriber::util::SubscriberInitExt;

/// The target of lines for whoever runs the server. A report goes to people
/// who are signed in, so it must not hold a code that resets the password.
pub const CONSOLE_ONLY: &str = "console_only";
/// How many lines are kept for a report.
const KEPT: usize = 500;

static LINES: Mutex<VecDeque<String>> = Mutex::new(VecDeque::new());

pub fn start() {
    printing_to(io::stdout).init();
}

fn printing_to<W: for<'a> MakeWriter<'a> + Send + Sync + 'static>(console: W) -> impl Subscriber {
    // The library for FinTS reports every step of a dialog.
    let level = Targets::new().with_default(LevelFilter::INFO).with_target("fints_client", LevelFilter::WARN);
    // It also warns with sums and texts of the bank, and a report holds neither.
    let private = [CONSOLE_ONLY, "fints_client"].map(|target| (target, LevelFilter::OFF));
    let shareable = Targets::new().with_default(LevelFilter::TRACE).with_targets(private);
    let kept = layer().with_target(false).with_ansi(false).with_writer(|| Keeper).with_filter(shareable);
    tracing_subscriber::registry().with(layer().with_target(false).with_writer(console)).with(kept).with(level)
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

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::*;

    #[test]
    fn lines_for_the_console_stay_out_of_the_report() {
        let console = Arc::new(tempfile::tempfile().unwrap());
        tracing::subscriber::with_default(printing_to(console.clone()), || {
            tracing::warn!(target: CONSOLE_ONLY, "a code");
            tracing::warn!(target: "fints_client::formats::mt940", "sum 12.34 announced");
            tracing::warn!("a line for all");
        });
        assert!(latest().contains("a line for all") && !latest().contains("a code") && !latest().contains("12.34"));
        let mut printed = String::new();
        io::Seek::rewind(&mut &*console).unwrap();
        io::Read::read_to_string(&mut &*console, &mut printed).unwrap();
        assert!(printed.contains("a line for all") && printed.contains("a code") && printed.contains("12.34"));
    }
}
