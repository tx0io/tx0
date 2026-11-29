//! What a command shows on standard error while it works, so that nobody wonders whether
//! it hangs.
//!
//! In a terminal it is one live line: a spinner, the phase (scanning the tree, reading the
//! changed files, analysing with a bar, the rate and the time left, the pass across files,
//! the report), and the file that takes long when one does. Elsewhere it is a plain line
//! every few seconds for runs that take longer than a few seconds, and nothing for the
//! hooks of coding agents, the servers and `--quiet`.
//!
//! A thread of its own reads the counts of a [`Progress`] every [`TICK`] and draws, so the
//! work pays nothing for it but the counting, and nothing at all without a display. The
//! line appears after [`DELAY`] and is cleared, under the same lock that draws it, before
//! the command writes its output.

use std::borrow::Cow;
use std::fmt::Write as _;
use std::io::Write as _;
use std::sync::mpsc::{self, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use tx0_check::{Phase, Progress};

use crate::console::{Console, count, duration};

/// Time between two frames in a terminal: 12.5 frames a second.
const TICK: Duration = Duration::from_millis(80);

/// How far back the rate for the time left looks.
const RECENT: Duration = Duration::from_secs(2);

/// Commands that end sooner show no progress, so a quick one does not flicker.
const DELAY: Duration = Duration::from_millis(90);

/// Outside a terminal: the first plain line after this long, then one every [`PLAIN_EVERY`].
const PLAIN_AFTER: Duration = Duration::from_secs(3);
const PLAIN_EVERY: Duration = Duration::from_secs(5);

const SPINNER: [char; 10] = ['⠋', '⠙', '⠹', '⠸', '⠼', '⠴', '⠦', '⠧', '⠇', '⠏'];

/// Erases the line the cursor is on and returns to its start.
const CLEAR: &str = "\r\x1b[2K";

/// How progress is shown.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Mode {
    /// A live line on a terminal.
    Live { color: bool, width: usize },
    /// A plain line now and then.
    Plain,
}

impl Mode {
    /// How `console` shows progress: live on a terminal, plain lines elsewhere, none with
    /// `--quiet`.
    pub(crate) fn of(console: &Console) -> Option<Self> {
        if console.quiet {
            None
        } else if console.progress() {
            Some(Self::Live { color: console.stderr_color(), width: console.width() })
        } else {
            Some(Self::Plain)
        }
    }
}

/// The drawing state, shared by the drawing thread and [`Activity::finish`].
struct Shared {
    /// Whether frames are drawn.
    active: bool,
    /// Whether a frame is on the screen now.
    drawn: bool,
    /// What the command does, for the phases the check does not name.
    label: Cow<'static, str>,
}

/// Progress shown while a command works; dropping it clears the line.
pub(crate) struct Activity {
    progress: Arc<Progress>,
    shared: Arc<Mutex<Shared>>,
    stop: Option<Sender<()>>,
    thread: Option<JoinHandle<()>>,
}

impl Activity {
    /// Starts showing progress in `mode`, or only holds the counts without one.
    pub(crate) fn start(mode: Option<Mode>, label: &'static str) -> Self {
        let progress = Arc::new(Progress::default());
        let shared = Arc::new(Mutex::new(Shared { active: true, drawn: false, label: Cow::Borrowed(label) }));
        let Some(mode) = mode else {
            return Self { progress, shared, stop: None, thread: None };
        };
        let (stop, stopped) = mpsc::channel::<()>();
        let (counts, state) = (Arc::clone(&progress), Arc::clone(&shared));
        // Tests set the delay to 0 to see progress on work of any length.
        let delay = std::env::var("TX0_PROGRESS_DELAY")
            .ok()
            .and_then(|ms| ms.parse().ok())
            .map(Duration::from_millis);
        // Without a delay, the first plain line is written before the work can end, however
        // late the thread runs.
        let (drawn, first) = mpsc::sync_channel::<()>(1);
        let wait_first = matches!(mode, Mode::Plain) && delay == Some(Duration::ZERO);
        let thread = std::thread::Builder::new()
            .name("tx0-progress".into())
            .spawn(move || match mode {
                Mode::Live { color, width } => {
                    live(&counts, &state, &stopped, delay.unwrap_or(DELAY), Look { color, width });
                }
                Mode::Plain => plain(&counts, &state, &stopped, delay.unwrap_or(PLAIN_AFTER), &drawn),
            })
            .ok();
        if wait_first && thread.is_some() {
            let _ = first.recv();
        }
        Self { progress, shared, stop: Some(stop), thread }
    }

    /// The counts the work adds to.
    pub(crate) fn progress(&self) -> Arc<Progress> {
        Arc::clone(&self.progress)
    }

    /// Names what the command does now, for work outside the check, such as waiting for a
    /// server, and shows progress again if it was finished.
    pub(crate) fn say(&self, what: impl Into<Cow<'static, str>>) {
        if let Ok(mut shared) = self.shared.lock() {
            shared.label = what.into();
            shared.active = true;
        }
        self.progress.set_phase(Phase::Other);
    }

    /// Names what the command does for as long as the guard lives, then what it did before.
    pub(crate) fn during(&self, what: impl Into<Cow<'static, str>>) -> Restore {
        let phase = self.progress.phase();
        let label = self.shared.lock().ok().map(|s| s.label.clone());
        self.say(what);
        Restore { progress: Arc::clone(&self.progress), shared: Arc::clone(&self.shared), phase, label }
    }

    /// Clears the line and draws no more, before the command writes its output. Returns at
    /// once when nothing is drawn.
    pub(crate) fn finish(&self) {
        let Ok(mut shared) = self.shared.lock() else { return };
        if shared.drawn {
            let mut err = std::io::stderr().lock();
            let _ = err.write_all(CLEAR.as_bytes()).and_then(|()| err.flush());
        }
        shared.active = false;
        shared.drawn = false;
    }
}

/// What [`Activity::during`] puts back.
pub(crate) struct Restore {
    progress: Arc<Progress>,
    shared: Arc<Mutex<Shared>>,
    phase: Phase,
    label: Option<Cow<'static, str>>,
}

impl Drop for Restore {
    fn drop(&mut self) {
        if let (Ok(mut shared), Some(label)) = (self.shared.lock(), self.label.take()) {
            shared.label = label;
        }
        self.progress.set_phase(self.phase);
    }
}

impl Drop for Activity {
    fn drop(&mut self) {
        self.finish();
        if let Some(stop) = self.stop.take() {
            let _ = stop.send(());
        }
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

/// Whether a command of this process shows progress, so that writing output costs only a
/// load when none does.
static SHOWN: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// The activity of the command this process runs, which checks count in and the output
/// finishes.
static CURRENT: Mutex<Option<Arc<Activity>>> = Mutex::new(None);

/// Starts showing progress for the command, until [`end`].
pub(crate) fn begin(console: &Console, label: &'static str) {
    begin_in(Mode::of(console), label);
}

/// [`begin`] in a mode chosen by the caller.
pub(crate) fn begin_in(mode: Option<Mode>, label: &'static str) {
    // Without a display nothing is counted at all.
    if mode.is_none() {
        return;
    }
    SHOWN.store(true, std::sync::atomic::Ordering::Relaxed);
    let activity = Arc::new(Activity::start(mode, label));
    if let Ok(mut current) = CURRENT.lock() {
        *current = Some(activity);
    }
}

/// The counts of the command's progress, if it shows any.
pub(crate) fn current() -> Option<Arc<Progress>> {
    CURRENT.lock().ok()?.as_ref().map(|a| a.progress())
}

/// Names what the command does now; see [`Activity::say`].
pub(crate) fn say(what: impl Into<Cow<'static, str>>) {
    let activity = CURRENT.lock().ok().and_then(|c| c.clone());
    if let Some(activity) = activity {
        activity.say(what);
    }
}

/// Names what the command does while the guard lives; see [`Activity::during`].
pub(crate) fn during(what: impl Into<Cow<'static, str>>) -> Option<Restore> {
    let activity = CURRENT.lock().ok().and_then(|c| c.clone());
    activity.map(|a| a.during(what))
}

/// Clears the line before output; see [`Activity::finish`].
pub(crate) fn finish() {
    if !SHOWN.load(std::sync::atomic::Ordering::Relaxed) {
        return;
    }
    let activity = CURRENT.lock().ok().and_then(|c| c.clone());
    if let Some(activity) = activity {
        activity.finish();
    }
}

/// Stops showing progress for the command.
pub(crate) fn end() {
    let activity = CURRENT.lock().ok().and_then(|mut c| c.take());
    drop(activity);
}

/// Output that clears the line of progress before it is written to.
pub(crate) struct Output<'a>(pub(crate) &'a mut dyn std::io::Write);

impl std::io::Write for Output<'_> {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        finish();
        self.0.write(buf)
    }

    fn write_all(&mut self, buf: &[u8]) -> std::io::Result<()> {
        finish();
        self.0.write_all(buf)
    }

    fn flush(&mut self) -> std::io::Result<()> {
        self.0.flush()
    }
}

#[derive(Clone, Copy)]
struct Look {
    color: bool,
    width: usize,
}

/// What the drawing thread remembers between frames.
#[derive(Clone, Debug, Default)]
pub(crate) struct Clock {
    tick: usize,
    /// The phase of the last frame and when it began.
    phase: Option<(Phase, Instant)>,
    /// When the first file was analysed, and how many were done then, for the rate.
    analysing: Option<(Instant, usize)>,
    /// The work done at the frames of the last seconds, in bytes when they are counted, else
    /// in files, for the time left: files are checked largest first, so the recent rate of
    /// bytes says more than the rate of files since the start.
    recent: std::collections::VecDeque<(Instant, u64)>,
}

impl Clock {
    pub(crate) fn note(&mut self, progress: &Progress, now: Instant) {
        let phase = progress.phase();
        if self.phase.is_none_or(|(p, _)| p != phase) {
            self.phase = Some((phase, now));
        }
        if phase == Phase::Analysing {
            if self.analysing.is_none() {
                // Files done before the first frame count too, or a fast start would read as 0/s.
                self.analysing = Some((now, 0));
            }
            self.recent.push_back((now, work(progress).0));
            while self.recent.len() > 1 && self.recent.front().is_some_and(|(at, _)| now - *at > RECENT) {
                self.recent.pop_front();
            }
        }
    }

    /// Work per second over the last seconds, if they span long enough to tell.
    fn recent_rate(&self, done: u64, now: Instant) -> Option<u64> {
        let &(at, before) = self.recent.front()?;
        (now - at >= RECENT / 4).then(|| {
            let millis = (now - at).as_millis().max(1);
            u64::try_from(u128::from(done.saturating_sub(before)) * 1000 / millis).unwrap_or(u64::MAX)
        })
    }

    /// About how long the analysis of files takes still, once the rate can be told: after two
    /// seconds and a twentieth of the work.
    pub(crate) fn time_left(&self, progress: &Progress, now: Instant) -> Option<Duration> {
        let (since, _) = self.analysing?;
        let (work_done, work_total) = work(progress);
        let recent = self.recent_rate(work_done, now).unwrap_or(0);
        (now - since >= Duration::from_secs(2)
            && recent > 0
            && work_done < work_total
            && work_done * 20 >= work_total)
            .then(|| Duration::from_secs((work_total - work_done) / recent + 1))
    }

    fn in_phase(&self, now: Instant) -> Duration {
        self.phase.map_or(Duration::ZERO, |(_, since)| now - since)
    }
}

fn live(
    progress: &Progress,
    shared: &Mutex<Shared>,
    stopped: &mpsc::Receiver<()>,
    delay: Duration,
    look: Look,
) {
    let start = Instant::now();
    let mut frame = String::with_capacity(512);
    let mut clock = Clock::default();
    // With no delay the first frame is drawn at once.
    let mut wait = delay.min(TICK);
    while let Err(RecvTimeoutError::Timeout) = stopped.recv_timeout(std::mem::replace(&mut wait, TICK)) {
        let now = Instant::now();
        clock.note(progress, now);
        if now - start < delay {
            wait = delay.saturating_sub(now - start).min(TICK);
            continue;
        }
        let Ok(mut state) = shared.lock() else { return };
        if !state.active {
            continue;
        }
        frame.clear();
        frame.push_str(CLEAR);
        let label = state.label.clone();
        draw(&mut frame, progress, &label, now - start, &clock, now, Some(look));
        clock.tick += 1;
        let mut err = std::io::stderr().lock();
        let _ = err.write_all(frame.as_bytes()).and_then(|()| err.flush());
        state.drawn = true;
    }
}

/// Writes a line of progress after `after` and then every `PLAIN_EVERY`, and tells `drawn`
/// after the first.
fn plain(
    progress: &Progress,
    shared: &Mutex<Shared>,
    stopped: &mpsc::Receiver<()>,
    after: Duration,
    drawn: &mpsc::SyncSender<()>,
) {
    let start = Instant::now();
    let mut clock = Clock::default();
    let mut next = after;
    let mut line = String::new();
    // The clock is noted every second, so phases are timed well enough for the rate.
    while let Err(RecvTimeoutError::Timeout) =
        stopped.recv_timeout(Duration::from_secs(1).min(next.saturating_sub(start.elapsed())))
    {
        let now = Instant::now();
        clock.note(progress, now);
        if now - start < next {
            continue;
        }
        next = (now - start) + PLAIN_EVERY;
        let Ok(state) = shared.lock() else { return };
        if !state.active {
            continue;
        }
        line.clear();
        line.push_str("tx0: ");
        draw(&mut line, progress, &state.label, now - start, &clock, now, None);
        line.push('\n');
        let mut err = std::io::stderr().lock();
        let _ = err.write_all(line.as_bytes()).and_then(|()| err.flush());
        let _ = drawn.try_send(());
    }
}

/// The work of the analysis done and in all: bytes when the check counts them, else files.
fn work(progress: &Progress) -> (u64, u64) {
    match progress.bytes() {
        (done, total) if total > 0 => (done, total),
        _ => (progress.done().min(progress.total()) as u64, progress.total() as u64),
    }
}

/// The name of a phase as the line shows it.
fn phase_name<'a>(progress: &Progress, label: &'a str) -> Cow<'a, str> {
    Cow::Borrowed(match progress.phase() {
        Phase::Starting | Phase::Other => return Cow::Borrowed(label),
        Phase::Scanning => match progress.scan().reading() {
            None => "scanning the tree",
            Some(_) => "reading changed files",
        },
        Phase::Analysing => "analysing",
        Phase::Summaries => "cross-file pass: reading summaries",
        Phase::Linking => "cross-file pass: linking types",
        Phase::CrossFile => "cross-file pass",
        Phase::Duplicates => "finding duplicated code",
        Phase::Report => "building the report",
    })
}

/// A rate per second of `n` things in `elapsed`.
fn rate(n: usize, elapsed: Duration) -> usize {
    let millis = elapsed.as_millis().max(1);
    usize::try_from(n as u128 * 1000 / millis).unwrap_or(usize::MAX)
}

/// One frame, or one plain line without `look`. Parts are left out from the right as the
/// line narrows; the bar is drawn only while files are analysed, whose total is known.
fn draw(
    out: &mut String,
    progress: &Progress,
    label: &str,
    elapsed: Duration,
    clock: &Clock,
    now: Instant,
    look: Option<Look>,
) {
    let color = look.is_some_and(|l| l.color);
    let room = look.map_or(usize::MAX, |l| l.width.saturating_sub(1));
    let paint = |out: &mut String, sgr: &str, text: &str| {
        if color && !sgr.is_empty() {
            let _ = write!(out, "\x1b[{sgr}m{text}\x1b[0m");
        } else {
            out.push_str(text);
        }
    };
    let name = phase_name(progress, label);
    let mut used = name.chars().count();
    if look.is_some() {
        paint(out, "36", &SPINNER[clock.tick % SPINNER.len()].to_string());
        out.push(' ');
        used += 2;
    }
    paint(out, "1", &name);
    // The parts after the name, most important first, each with its color.
    let time = (duration(elapsed), "2");
    let mut parts: Vec<(String, &str)> = Vec::new();
    let mut bar: Option<usize> = None;
    let phase = progress.phase();
    match phase {
        Phase::Scanning => match progress.scan().reading() {
            None => parts.extend([(format!("{} files", count(progress.scan().listed())), ""), time]),
            Some((done, total)) => {
                parts.push((format!("{}/{} files", count(done), count(total)), ""));
                parts.push(time);
                parts.push((format!("{}/s", count(rate(done, clock.in_phase(now)))), "2"));
            }
        },
        Phase::Analysing => {
            let (total, done) = (progress.total(), progress.done().min(progress.total()));
            // The bar follows the bytes, which the time follows more closely than files.
            let (work_done, work_total) = work(progress);
            bar = Some(usize::try_from((work_done * 20).checked_div(work_total).unwrap_or(0)).unwrap_or(20));
            parts.push((format!("{}/{} files", count(done), count(total)), ""));
            if let Some(slow) = progress.slow_file() {
                parts.push((format!("at {slow}"), "33"));
            }
            parts.push(time);
            parts.push((format!("{} cached", count(progress.cached())), "2"));
            if let Some((since, before)) = clock.analysing {
                let spent = now - since;
                let speed = rate(done.saturating_sub(before), spent);
                parts.push((format!("{}/s", count(speed)), "2"));
                if let Some(left) = clock.time_left(progress, now) {
                    parts.push((format!("about {} left", duration(left)), "2"));
                }
            }
        }
        Phase::Summaries | Phase::CrossFile => {
            let (done, total) = progress.step();
            if total > 0 {
                parts.push((format!("{}/{} files", count(done), count(total)), ""));
            }
            parts.push(time);
        }
        Phase::Starting | Phase::Linking | Phase::Duplicates | Phase::Report | Phase::Other => {
            parts.push(time);
        }
    }
    let fits = |used: usize, part: usize| used + 2 + part <= room;
    if let Some(filled) = bar.filter(|_| look.is_some()) {
        let first = parts.first().map_or(0, |(p, _)| p.chars().count());
        if fits(used, 20 + 2 + first) {
            out.push_str("  ");
            paint(out, "36", &"━".repeat(filled));
            paint(out, "2", &"─".repeat(20 - filled));
            used += 22;
        }
    }
    for (part, sgr) in &parts {
        let mut width = part.chars().count();
        let mut text = Cow::Borrowed(part.as_str());
        if !fits(used, width) {
            // A long path is shortened from the left, so its name stays.
            if !part.starts_with("at ") || !fits(used, 12) {
                break;
            }
            let keep = room.saturating_sub(used + 2 + 4);
            let tail: String = part.chars().rev().take(keep).collect::<Vec<_>>().into_iter().rev().collect();
            text = Cow::Owned(format!("at …{tail}"));
            width = text.chars().count();
        }
        out.push_str(if look.is_some() { "  " } else { ", " });
        paint(out, sgr, &text);
        used += 2 + width;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn frame(progress: &Progress, width: usize, clock: &Clock, now: Instant) -> String {
        let mut out = String::new();
        let look = Some(Look { color: false, width });
        draw(&mut out, progress, "checking", Duration::from_millis(1_500), clock, now, look);
        out
    }

    #[test]
    fn frames_name_the_phase_and_fit_the_width() {
        let progress = Progress::default();
        let now = Instant::now();
        let mut clock = Clock { tick: 3, ..Clock::default() };
        assert_eq!(frame(&progress, 80, &clock, now), "⠸ checking  1.5 s");
        progress.set_phase(Phase::Scanning);
        assert_eq!(frame(&progress, 80, &clock, now), "⠸ scanning the tree  0 files  1.5 s");
        progress.add_total(97_012);
        progress.set_phase(Phase::Analysing);
        clock.note(&progress, now.checked_sub(Duration::from_secs(2)).unwrap());
        progress.add_done(41_210, 12_004);
        assert_eq!(
            frame(&progress, 140, &clock, now),
            "⠸ analysing  ━━━━━━━━────────────  41 210/97 012 files  1.5 s  12 004 cached  20 605/s  about 3.0 s left"
        );
        assert_eq!(
            frame(&progress, 60, &clock, now),
            "⠸ analysing  ━━━━━━━━────────────  41 210/97 012 files"
        );
        for width in [20, 40, 60, 80, 120] {
            let line = frame(&progress, width, &clock, now);
            assert!(line.chars().count() < width, "{width}: {line}");
        }
        progress.set_phase(Phase::CrossFile);
        progress.set_step_total(34_566);
        progress.add_step(1_200);
        assert_eq!(frame(&progress, 100, &clock, now), "⠸ cross-file pass  1 200/34 566 files  1.5 s");
        progress.set_phase(Phase::Report);
        assert_eq!(frame(&progress, 100, &clock, now), "⠸ building the report  1.5 s");
    }

    #[test]
    fn plain_lines_have_no_spinner_bar_or_escapes() {
        let progress = Progress::default();
        progress.add_total(10);
        progress.set_phase(Phase::Analysing);
        progress.add_done(4, 0);
        let mut out = String::new();
        draw(
            &mut out,
            &progress,
            "checking",
            Duration::from_secs(4),
            &Clock::default(),
            Instant::now(),
            None,
        );
        assert_eq!(out, "analysing, 4/10 files, 4.0 s, 0 cached");
    }
}
