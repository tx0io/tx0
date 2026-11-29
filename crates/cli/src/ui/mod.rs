//! `tx0 ui`: a terminal application for the findings of a tree, on ratatui and crossterm.
//!
//! The overview counts the findings by theme; from there a stack of views goes down
//! to a rule, a file and a finding shown in its code, and Esc goes back. Keys are listed in
//! a bar at the top that changes with the view, `:` takes commands by name, `/` filters the
//! list in view, and `?` lists everything.
//!
//! The interface runs on the main thread and only draws and reacts to input. Checking,
//! watching and writing files happen in the [`engine`], which sends findings as they
//! change; terminal input is read on a thread of its own. Both arrive on one channel, so
//! while nothing happens the process waits and uses no time. Frames are drawn only when
//! something changed, and long lists are searched in slices between frames, so a key is
//! answered within a frame also with a hundred thousand findings.
//!
//! Nothing here runs unless `tx0 ui` is started: ratatui and crossterm are not touched by
//! any other command.

// Cell positions are `u16`, as terminals count them; values are limited to the screen
// before they are narrowed.
#![allow(clippy::cast_possible_truncation)]

mod app;
mod command;
mod draw;
mod engine;
mod highlight;
mod input;
mod model;
mod settings;
mod theme;
mod views;
pub(crate) mod words;

#[cfg(test)]
mod frames;

use std::env;
use std::fmt::Write as _;
use std::io::{self, Write as _};
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::time::{Duration, Instant};

use crossterm::event::{self, Event, KeyEventKind};
use crossterm::{cursor, execute, terminal};
use ratatui::Terminal;
use ratatui::backend::CrosstermBackend;
use tx0_tui::{ColorEnv, ColorMode};

use crate::check::{Tree, checker};
use crate::{Context, Error, Target};
use app::{App, Effect, Mode};
use engine::{Request, Update};
use theme::Theme;

pub(crate) const HELP: &str = "\
usage: tx0 ui [PATH...] [--root DIR] [--tier T] [--profile P] [--use LIST]

Browse the findings of the tree in the terminal and act on them. The view follows the
files: a save shows its findings at once. PATHs limit it to some files and directories.

  --root DIR    the root of the tree, as for `tx0 check`
  --tier T      use tier T instead of the one in tx0.toml
  --profile P   use the profile agent, ci or audit, or none
  --use LIST    choose packs and depth over tx0.toml, as for `tx0 check`

The overview counts the findings by theme: security, reliability, performance,
maintainability, style, accessibility and frameworks. Enter (or 1 to 7) opens a theme by
pack, then a pack by rule, a file and a finding in its code; Esc goes back. o groups a list
by theme, pack, rule, file, area, language, level, tier, depth or new; :pack and :depth
open the findings of a pack or a theme, or of the rules of one depth. The bar at the top lists the keys that apply, and a click on one does the same.

keys:
  enter, esc      open; back one level            j k, ↓ ↑        move
  :               a command, completed with tab   /               filter the list
  g               go to: an area, all rules, files, findings, the settings
  f               apply the fix                   s               suppress, with a reason
  e               open in $EDITOR at the line     y               copy the finding's id
  a               all actions on the finding: turn its rule off here or everywhere
  n N             next and previous finding       o               group the list by ...
  d F L           new only; fixable only; lowest level
  x               clear the filters               t               next tier
  r               check again, reread tx0.toml    ,               the settings
  ?               all keys                        q               quit

The settings show every setting of tx0.toml with its value, where it comes from and what it
does, the tier and depth of every pack, and the catalogue of rules. A change is shown as a diff of tx0.toml before it is
written; comments and formatting stay as they were.

A fix that may change behaviour asks before it is applied. A change of tx0.toml or of the
baseline is read at once. Where the system cannot watch the files, tx0 ui looks for
changes every 2 seconds and says so; TX0_UI_POLL=1 asks for that, for file systems
where watching does not work. With --timings, frame times, the time from a key to its
frame, update times and the peak memory are printed when the interface ends.

Colors follow NO_COLOR, COLORTERM and TERM, and lines and signs fall back to ASCII where the
locale is not UTF-8. A finding is new when it is neither in the baseline nor in the last
check that `tx0 check --delta` recorded.
";

/// The options of `tx0 ui`.
#[derive(Clone, Debug)]
pub(crate) struct Options {
    pub(crate) choice: crate::check::Choice,
}

/// The file in the cache directory whose presence means the first-run popup was read.
const HINT_FILE: &str = "ui-hint-read";

/// What reaches the main thread: input with the time it was read, or an update.
enum Message {
    Input(Event, Instant),
    Update(Update),
    /// A file read or highlighted by the worker: its path, its text when the worker read
    /// it, the length of the text it highlighted (`usize::MAX` when it cannot be read),
    /// and the result.
    Loaded(String, Option<String>, usize, highlight::Highlighted),
}

/// Runs the interface until the user quits.
pub(crate) fn run(target: &Target, options: &Options, context: &Context) -> Result<(), Error> {
    if !tx0_sys::term::is_interactive() {
        return Err(Error::Invalid("tx0 ui needs a terminal; use tx0 check to report findings".into()));
    }
    let var = |name: &str| env::var(name).ok();
    let (term, colorterm, program, no_color) =
        (var("TERM"), var("COLORTERM"), var("TERM_PROGRAM"), var("NO_COLOR"));
    let mode = ColorMode::detect(ColorEnv {
        term: term.as_deref(),
        colorterm: colorterm.as_deref(),
        term_program: program.as_deref(),
        no_color: no_color.as_deref(),
    });
    let unicode = theme::unicode_from_env(
        var("LC_ALL").as_deref(),
        var("LC_CTYPE").as_deref(),
        var("LANG").as_deref(),
        term.as_deref(),
    );
    let io = |e| Error::Io(PathBuf::from("<terminal>"), e);
    // Terminals answer within milliseconds, and the answer to the device attributes ends the
    // wait. The limit is generous because an answer that comes after it would reach the
    // interface as typed keys: `/` opens the filter, which then takes every key, `q` too.
    let background = query_background(Duration::from_secs(1));
    let dark = background
        .map(|(r, g, b)| theme::is_dark(r, g, b))
        .or_else(|| var("COLORFGBG").and_then(|v| theme::dark_from_colorfgbg(&v)))
        .unwrap_or(true);

    let checker = checker();
    let tier = Tree::open(&target.root, &checker, context, &options.choice)?.config.tier;
    let (sender, messages) = channel();
    let updates = sender.clone();
    let counts = std::sync::Arc::new(tx0_check::Progress::default());
    let requests = engine::spawn(
        target.clone(),
        context.clone(),
        options.choice.clone(),
        std::sync::Arc::clone(&counts),
        move |update| {
            let _ = updates.send(Message::Update(update));
        },
    );
    let mut app =
        App::new(checker, Theme::new(dark, mode, unicode), target.root.clone(), tier, requests.clone());
    app.status.counts = Some(counts);
    app.flag_tier = options.choice.tier;
    app.highlighter = Some(spawn_reader(target.root.clone(), sender.clone()));
    let hint_file = context.cache.join(HINT_FILE);
    if !hint_file.exists() {
        app.mode = Mode::Welcome;
        app.hint_file = Some(hint_file);
    }

    install_panic_hook();
    let mut session = Session::start(sender).map_err(io)?;
    let result = event_loop(&mut app, &mut session, &messages, &requests).map_err(io);
    drop(session);
    if context.timings {
        eprint!("{}", timings_report(&app));
    }
    result
}

/// Asks the terminal for its background color before the interface takes it over, and
/// waits up to `timeout`. The primary device attributes are asked last: every terminal
/// answers them, so their answer ends the wait early. A terminal that answers them first,
/// as a multiplexer may, gets a moment more for the color, so that its answer is not read
/// as typed keys later.
fn query_background(timeout: Duration) -> Option<(u8, u8, u8)> {
    use tx0_tui::input::{Parser, Reply};
    let mut terminal = tx0_sys::term::Terminal::open().ok()?;
    terminal.enable_raw().ok()?;
    terminal.write_all(b"\x1b]11;?\x1b\\\x1b[c").ok()?;
    let mut deadline = Instant::now() + timeout;
    let mut parser = Parser::new();
    let mut events = Vec::new();
    let mut buffer = [0u8; 1024];
    let mut background = None;
    let mut attributes = false;
    loop {
        let left = deadline.saturating_duration_since(Instant::now());
        if left.is_zero() {
            break;
        }
        if !terminal.wait(Some(left)).ok()?.input {
            continue;
        }
        let n = terminal.read(&mut buffer).ok()?;
        parser.feed(&buffer[..n], &mut events);
        for event in events.drain(..) {
            match event {
                tx0_tui::Event::Reply(Reply::Background(r, g, b)) => {
                    background = Some((r, g, b));
                    if attributes {
                        return background;
                    }
                }
                tx0_tui::Event::Reply(Reply::Attributes) if background.is_some() => return background,
                tx0_tui::Event::Reply(Reply::Attributes) => {
                    attributes = true;
                    deadline = deadline.min(Instant::now() + Duration::from_millis(50));
                }
                _ => {}
            }
        }
    }
    background
}

/// Starts the thread that reads files and highlights them with tx0's parsers, so that
/// opening a large file never holds up a frame.
fn spawn_reader(root: PathBuf, sender: Sender<Message>) -> Sender<(String, Option<String>)> {
    let (requests, incoming) = channel::<(String, Option<String>)>();
    std::thread::spawn(move || {
        let checker = checker();
        while let Ok((path, given)) = incoming.recv() {
            let (text, read) = match given {
                Some(text) => (text, false),
                None => {
                    if let Ok(text) = std::fs::read_to_string(root.join(&path)) {
                        (text, true)
                    } else {
                        let unreadable =
                            Message::Loaded(path, None, usize::MAX, highlight::Highlighted::default());
                        if sender.send(unreadable).is_err() {
                            return;
                        }
                        continue;
                    }
                }
            };
            let pack = checker.packs().iter().find(|p| p.handles(&path));
            let highlighted = pack.map(|p| highlight::highlight(p, &text)).unwrap_or_default();
            let length = text.len();
            let message = Message::Loaded(path, read.then_some(text), length, highlighted);
            if sender.send(message).is_err() {
                return;
            }
        }
    });
    requests
}

/// The terminal, taken over: raw mode, the alternate screen, mouse reports, bracketed
/// paste and focus reports, and a thread that reads input. Dropping it gives everything
/// back.
struct Session {
    terminal: Terminal<CrosstermBackend<io::BufWriter<io::Stdout>>>,
    /// Set to stop the input thread from reading, while an editor runs; it answers by
    /// setting `parked`.
    paused: Arc<AtomicBool>,
    parked: Arc<AtomicBool>,
}

fn enter(out: &mut impl io::Write) -> io::Result<()> {
    terminal::enable_raw_mode()?;
    execute!(
        out,
        terminal::EnterAlternateScreen,
        cursor::Hide,
        event::EnableMouseCapture,
        event::EnableBracketedPaste,
        event::EnableFocusChange
    )
}

fn leave(out: &mut impl io::Write) -> io::Result<()> {
    execute!(
        out,
        event::DisableFocusChange,
        event::DisableBracketedPaste,
        event::DisableMouseCapture,
        cursor::Show,
        terminal::LeaveAlternateScreen
    )?;
    terminal::disable_raw_mode()
}

/// Gives the terminal back before a panic is reported, so the report can be read.
fn install_panic_hook() {
    let previous = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let _ = leave(&mut io::stdout());
        previous(info);
    }));
}

impl Session {
    fn start(sender: Sender<Message>) -> io::Result<Self> {
        let mut out = io::stdout();
        enter(&mut out)?;
        let terminal = Terminal::new(CrosstermBackend::new(io::BufWriter::with_capacity(1 << 17, out)))?;
        let paused = Arc::new(AtomicBool::new(false));
        let parked = Arc::new(AtomicBool::new(false));
        let (p, k) = (paused.clone(), parked.clone());
        std::thread::spawn(move || read_input(&sender, &p, &k));
        Ok(Self { terminal, paused, parked })
    }

    /// Hands the terminal to another program, such as an editor, until `resume`.
    fn suspend(&mut self) -> io::Result<()> {
        self.paused.store(true, Ordering::SeqCst);
        let deadline = Instant::now() + Duration::from_millis(500);
        while !self.parked.load(Ordering::SeqCst) && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(5));
        }
        leave(self.terminal.backend_mut())
    }

    fn resume(&mut self) -> io::Result<()> {
        enter(self.terminal.backend_mut())?;
        self.terminal.clear()?;
        self.paused.store(false, Ordering::SeqCst);
        Ok(())
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        self.paused.store(true, Ordering::SeqCst);
        let _ = leave(self.terminal.backend_mut());
    }
}

/// Reads terminal input and sends it with the time it arrived. It looks every 100 ms
/// whether it should pause, which an editor started from the interface needs.
fn read_input(sender: &Sender<Message>, paused: &AtomicBool, parked: &AtomicBool) {
    loop {
        if paused.load(Ordering::SeqCst) {
            parked.store(true, Ordering::SeqCst);
            std::thread::sleep(Duration::from_millis(10));
            continue;
        }
        parked.store(false, Ordering::SeqCst);
        match event::poll(Duration::from_millis(100)) {
            Ok(true) => match event::read() {
                Ok(event) => {
                    let at = Instant::now();
                    for event in escapes_apart(event) {
                        if sender.send(Message::Input(event, at)).is_err() {
                            return;
                        }
                    }
                }
                Err(_) => return,
            },
            Ok(false) => {}
            Err(_) => return,
        }
    }
}

/// The event, or two Escapes for Alt-Esc: two Escapes read together, as when Esc is pressed
/// twice quickly or the bytes come batched over a remote connection, are decoded as Alt-Esc,
/// which nothing is bound to.
fn escapes_apart(event: Event) -> Vec<Event> {
    use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
    match event {
        Event::Key(key) if key.code == KeyCode::Esc && key.modifiers.contains(KeyModifiers::ALT) => {
            let esc = KeyEvent { modifiers: key.modifiers - KeyModifiers::ALT, ..key };
            vec![Event::Key(esc), Event::Key(esc)]
        }
        event => vec![event],
    }
}

/// How long a slice of searching may take before the next frame.
const SLICE: Duration = Duration::from_millis(8);

fn event_loop(
    app: &mut App,
    session: &mut Session,
    messages: &Receiver<Message>,
    requests: &Sender<Request>,
) -> io::Result<()> {
    let mut pending_inputs: Vec<(Instant, String)> = Vec::new();
    loop {
        {
            app.tick(Instant::now() + SLICE);
            let start = Instant::now();
            session.terminal.draw(|frame| draw::draw(app, frame))?;
            let now = Instant::now();
            let elapsed = now - start;
            app.status.frame = Some(elapsed);
            if app.frame_times.len() < 1_000_000 {
                app.frame_times.push(elapsed.as_secs_f64() * 1000.0);
                for (at, what) in pending_inputs.drain(..) {
                    let millis = (now - at).as_secs_f64() * 1000.0;
                    app.input_latency.push(millis);
                    app.slowest.push((millis, what));
                    if app.slowest.len() > 64 {
                        app.slowest.sort_by(|a, b| b.0.total_cmp(&a.0));
                        app.slowest.truncate(8);
                    }
                }
            }
            pending_inputs.clear();
        }
        if app.quit {
            return Ok(());
        }
        if app.status.note.as_ref().is_some_and(|(_, at)| at.elapsed() >= app::NOTE) {
            app.status.note = None;
        }
        let timeout = if app.working() {
            Some(Duration::ZERO)
        } else if app.animating() {
            Some(Duration::from_millis(80))
        } else {
            app.status
                .note
                .as_ref()
                .map(|(_, at)| app::NOTE.saturating_sub(at.elapsed()) + Duration::from_millis(5))
        };
        let first = match timeout {
            Some(timeout) => match messages.recv_timeout(timeout) {
                Ok(message) => Some(message),
                Err(RecvTimeoutError::Timeout) => None,
                Err(RecvTimeoutError::Disconnected) => return Ok(()),
            },
            None => match messages.recv() {
                Ok(message) => Some(message),
                Err(_) => return Ok(()),
            },
        };
        // The loop draws after a timeout too: a spinner turns, a message ends, a search
        // goes on.
        let mut next = first;
        while let Some(message) = next {
            match message {
                Message::Update(update) => app.apply(update),
                Message::Loaded(path, text, length, highlighted) => {
                    app.loaded(&path, text, length, highlighted);
                }
                Message::Input(event, at) => {
                    pending_inputs.push((at, describe(&event, app)));
                    match handle(app, &event, requests) {
                        Effect::None => {}
                        Effect::Copy(text) => {
                            let out = session.terminal.backend_mut();
                            out.write_all(&osc52(&text))?;
                            out.flush()?;
                            app.note(format!("Sent {text} to the terminal's clipboard."));
                        }
                        Effect::Edit(path, line, column) => {
                            session.suspend()?;
                            let result = open_editor(&app.root, &path, line, column);
                            session.resume()?;
                            if let Err(error) = result {
                                app.note(error);
                            }
                        }
                    }
                }
            }
            if app.quit {
                break;
            }
            next = messages.try_recv().ok();
        }
    }
}

/// An input in words, with the view it came in, for the slowest inputs of `--timings`.
fn describe(event: &Event, app: &App) -> String {
    let what = match event {
        Event::Key(key) => format!("{:?}", key.code),
        Event::Mouse(mouse) => format!("{:?}", mouse.kind),
        Event::Paste(_) => "paste".to_owned(),
        Event::Resize(..) => "resize".to_owned(),
        other => format!("{other:?}"),
    };
    format!("{what} in {:?}", app.view().kind)
}

fn handle(app: &mut App, event: &Event, requests: &Sender<Request>) -> Effect {
    match event {
        Event::Key(key) if key.kind != KeyEventKind::Release => app.key(*key),
        Event::Mouse(mouse) => app.mouse(*mouse),
        Event::Paste(text) => {
            match &mut app.mode {
                Mode::Filter(line) => {
                    line.insert(text);
                    let text = line.text.clone();
                    app.set_query(&text);
                }
                Mode::Reason(line) | Mode::Edit { line, .. } => line.insert(text),
                Mode::Command(prompt) => prompt.line.insert(text),
                _ => {}
            }
            Effect::None
        }
        Event::FocusGained => {
            let _ = requests.send(Request::Focus(true));
            Effect::None
        }
        Event::FocusLost => {
            let _ = requests.send(Request::Focus(false));
            Effect::None
        }
        _ => Effect::None,
    }
}

/// Percentiles of frame times, of the time from input to the frame that shows it, and of
/// updates after changes, with the peak memory, printed after the session with `--timings`.
fn timings_report(app: &App) -> String {
    let summary = |name: &str, values: &[f64]| {
        if values.is_empty() {
            return format!("{name}: none\n");
        }
        let mut sorted = values.to_vec();
        sorted.sort_by(f64::total_cmp);
        let at = |percent: usize| sorted[(sorted.len() - 1) * percent / 100];
        let count = u32::try_from(sorted.len()).unwrap_or(u32::MAX);
        let mean = sorted.iter().sum::<f64>() / f64::from(count);
        format!(
            "{name}: {} times, mean {mean:.2} ms, median {:.2} ms, 95th percentile {:.2} ms, max {:.2} ms\n",
            sorted.len(),
            at(50),
            at(95),
            at(100)
        )
    };
    let mut out = summary("frames", &app.frame_times);
    out.push_str(&summary("input to frame", &app.input_latency));
    let mut slowest = app.slowest.clone();
    slowest.sort_by(|a, b| b.0.total_cmp(&a.0));
    if !slowest.is_empty() {
        let list: Vec<String> =
            slowest.iter().take(5).map(|(ms, what)| format!("{what} {ms:.1} ms")).collect();
        let _ = writeln!(out, "slowest inputs: {}", list.join(", "));
    }
    out.push_str(&summary("updates after changes", &app.update_times));
    let _ = writeln!(out, "findings: {}", app.model.items.len());
    if let Some(peak) = tx0_sys::usage::peak_memory() {
        let _ = writeln!(out, "peak memory: {} MiB", peak >> 20);
    }
    out
}

/// Opens `path` at a line in the user's editor: `$VISUAL`, `$EDITOR` or `vi`.
fn open_editor(root: &std::path::Path, path: &str, line: u32, column: u32) -> Result<(), String> {
    let editor = env::var("VISUAL").ok().filter(|v| !v.trim().is_empty()).or_else(|| env::var("EDITOR").ok());
    let editor = editor.filter(|v| !v.trim().is_empty()).unwrap_or_else(|| "vi".into());
    let mut words = editor.split_whitespace();
    let program = words.next().unwrap_or("vi");
    let mut command = std::process::Command::new(program);
    command.args(words).current_dir(root);
    let name = std::path::Path::new(program).file_name().and_then(|n| n.to_str()).unwrap_or(program);
    match name {
        "code" | "code-insiders" | "codium" | "cursor" | "windsurf" => {
            command.arg("--goto").arg(format!("{path}:{line}:{column}"));
        }
        "subl" | "zed" | "hx" | "helix" => {
            command.arg(format!("{path}:{line}:{column}"));
        }
        _ => {
            command.arg(format!("+{line}")).arg(path);
        }
    }
    match command.status() {
        Ok(status) if status.success() => Ok(()),
        Ok(status) => Err(format!("{editor} exited with {status}")),
        Err(error) => Err(format!("cannot start {editor}: {error}")),
    }
}

/// The OSC 52 sequence that puts `text` on the clipboard of terminals that allow it.
fn osc52(text: &str) -> Vec<u8> {
    let mut out = b"\x1b]52;c;".to_vec();
    out.extend_from_slice(tx0_net::base64_encode(text.as_bytes()).as_bytes());
    out.push(0x07);
    out
}
