//! The live line of progress on standard error: a spinner, a bar, files done of all, how
//! many came from the cache, the time so far and the rate.
//!
//! A thread of its own reads the counts of a [`Progress`] every [`TICK`] and redraws one
//! line into a buffer it keeps, so the check pays nothing for it but the counting. Nothing
//! is drawn for checks that end within [`DELAY`], and the line is cleared before the
//! report is written.

use std::fmt::Write as _;
use std::io::Write as _;
use std::sync::Arc;
use std::sync::mpsc::{self, RecvTimeoutError, Sender};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use tx0_check::Progress;

use crate::console::{Console, count, duration};

/// Time between two frames.
const TICK: Duration = Duration::from_millis(80);

/// Checks shorter than this show no progress at all, so a quick check does not flicker.
const DELAY: Duration = Duration::from_millis(120);

const SPINNER: [char; 10] = ['⠋', '⠙', '⠹', '⠸', '⠼', '⠴', '⠦', '⠧', '⠇', '⠏'];

/// Erases the line the cursor is on and returns to its start.
const CLEAR: &str = "\r\x1b[2K";

/// A line of progress drawn while the work runs; dropping it clears the line.
pub(crate) struct Spinner {
    progress: Arc<Progress>,
    stop: Option<Sender<()>>,
    thread: Option<JoinHandle<()>>,
}

impl Spinner {
    /// Starts drawing on standard error if the console shows progress; otherwise the
    /// spinner only holds the counts.
    pub(crate) fn start(console: &Console, label: &'static str) -> Self {
        let progress = Arc::new(Progress::default());
        if !console.progress() {
            return Self { progress, stop: None, thread: None };
        }
        let (stop, stopped) = mpsc::channel::<()>();
        let counts = Arc::clone(&progress);
        let (color, width) = (console.stderr_color(), console.width());
        // Tests set the delay to 0 to see the line on checks of any length.
        let delay = std::env::var("TX0_PROGRESS_DELAY")
            .ok()
            .and_then(|ms| ms.parse().ok())
            .map_or(DELAY, Duration::from_millis);
        let thread = std::thread::spawn(move || {
            let start = Instant::now();
            let mut frame = String::with_capacity(256);
            let mut drawn = false;
            let mut tick = 0usize;
            // With no delay the first frame is drawn at once.
            let mut wait = if delay.is_zero() { Duration::ZERO } else { TICK };
            while let Err(RecvTimeoutError::Timeout) =
                stopped.recv_timeout(std::mem::replace(&mut wait, TICK))
            {
                let elapsed = start.elapsed();
                if elapsed < delay {
                    continue;
                }
                frame.clear();
                frame.push_str(CLEAR);
                draw(&mut frame, &counts, label, elapsed, tick, Look { color, width });
                tick += 1;
                let mut err = std::io::stderr().lock();
                let _ = err.write_all(frame.as_bytes()).and_then(|()| err.flush());
                drawn = true;
            }
            if drawn {
                let mut err = std::io::stderr().lock();
                let _ = err.write_all(CLEAR.as_bytes()).and_then(|()| err.flush());
            }
        });
        Self { progress, stop: Some(stop), thread: Some(thread) }
    }

    /// The counts the work adds to.
    pub(crate) fn progress(&self) -> Arc<Progress> {
        Arc::clone(&self.progress)
    }

    fn stop_drawing(&mut self) {
        if let Some(stop) = self.stop.take() {
            let _ = stop.send(());
        }
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

impl Drop for Spinner {
    fn drop(&mut self) {
        self.stop_drawing();
    }
}

#[derive(Clone, Copy)]
struct Look {
    color: bool,
    width: usize,
}

/// One frame, fitted to the width: parts are left out from the right as it narrows.
fn draw(out: &mut String, progress: &Progress, label: &str, elapsed: Duration, tick: usize, look: Look) {
    let (total, done, cached) = (progress.total(), progress.done(), progress.cached());
    let spinner = SPINNER[tick % SPINNER.len()];
    let paint = |out: &mut String, sgr: &str, text: &str| {
        if look.color {
            let _ = write!(out, "\x1b[{sgr}m{text}\x1b[0m");
        } else {
            out.push_str(text);
        }
    };
    let mut used = 2 + label.chars().count();
    paint(out, "36", &spinner.to_string());
    out.push(' ');
    paint(out, "1", label);
    if total == 0 {
        // The tree is still being read: no count yet.
        let time = duration(elapsed);
        if used + 2 + time.chars().count() <= look.width {
            out.push_str("  ");
            paint(out, "2", &time);
        }
        return;
    }
    let files = format!("{}/{} files", count(done.min(total)), count(total));
    let cached = format!("{} cached", count(cached));
    let time = duration(elapsed);
    let millis = elapsed.as_millis().max(1);
    let rate = format!("{}/s", count(usize::try_from(done as u128 * 1000 / millis).unwrap_or(usize::MAX)));
    let bar_width = 20;
    let room = look.width.saturating_sub(1);
    let fits = |used: usize, part: usize| used + 2 + part <= room;
    if fits(used, bar_width + files.len()) {
        out.push_str("  ");
        let filled = (done.min(total) * bar_width).checked_div(total).unwrap_or(0);
        paint(out, "36", &"━".repeat(filled));
        paint(out, "2", &"─".repeat(bar_width - filled));
        used += 2 + bar_width;
    }
    for (part, sgr) in [(&files, ""), (&cached, "2"), (&time, "2"), (&rate, "2")] {
        let width = part.chars().count();
        if !fits(used, width) {
            break;
        }
        out.push_str("  ");
        if sgr.is_empty() {
            out.push_str(part);
        } else {
            paint(out, sgr, part);
        }
        used += 2 + width;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn frame(progress: &Progress, width: usize) -> String {
        let mut out = String::new();
        draw(&mut out, progress, "checking", Duration::from_millis(1_500), 3, Look { color: false, width });
        out
    }

    #[test]
    fn frames_fit_the_width() {
        let progress = Progress::default();
        assert_eq!(frame(&progress, 80), "⠸ checking  1.5 s");
        progress.add_total(97_012);
        progress.add_done(41_210, 12_004);
        assert_eq!(
            frame(&progress, 120),
            "⠸ checking  ━━━━━━━━────────────  41 210/97 012 files  12 004 cached  1.5 s  27 473/s"
        );
        assert_eq!(frame(&progress, 60), "⠸ checking  ━━━━━━━━────────────  41 210/97 012 files");
        for width in [20, 40, 60, 80, 120] {
            let line = frame(&progress, width);
            assert!(line.chars().count() < width, "{width}: {line}");
        }
    }
}
