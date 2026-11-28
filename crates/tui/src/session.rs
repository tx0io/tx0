//! A full-screen session on the real terminal.
//!
//! [`Session::start`] puts the terminal into raw mode, switches to the alternate screen and
//! turns on mouse reports and bracketed paste; dropping the session, or
//! [`Session::suspend`], undoes all of it. In between, [`Session::poll`] waits for input,
//! resizes and wake-ups, and [`Session::draw`] renders a frame.

use std::io;
use std::time::{Duration, Instant};

use tx0_sys::term::{Terminal, Waker};

use crate::buffer::Buffer;
use crate::input::{Event, Parser, Reply};
use crate::render::Renderer;
use crate::style::ColorMode;

/// Turns on the alternate screen, hides the cursor, and asks for mouse reports (buttons,
/// drags, SGR encoding), bracketed paste and focus reports.
const ENTER: &[u8] = b"\x1b[?1049h\x1b[?25l\x1b[?1000h\x1b[?1002h\x1b[?1006h\x1b[?2004h\x1b[?1004h";
/// Undoes `ENTER` in reverse order.
const LEAVE: &[u8] = b"\x1b[?1004l\x1b[?2004l\x1b[?1006l\x1b[?1002l\x1b[?1000l\x1b[0m\x1b[?25h\x1b[?1049l";

/// How long to wait for the rest of a sequence after a lone `ESC`.
const ESCAPE_DELAY: Duration = Duration::from_millis(25);

/// What the terminal said about itself.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Capabilities {
    /// Its background color, if it answered.
    pub background: Option<(u8, u8, u8)>,
    /// Whether it supports synchronized updates, if it answered.
    pub synchronized: Option<bool>,
}

/// What [`Session::poll`] found.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Polled {
    pub events: Vec<Event>,
    pub resized: bool,
    pub woken: bool,
}

/// The terminal, taken over for a full-screen interface.
#[derive(Debug)]
pub struct Session {
    terminal: Terminal,
    renderer: Renderer,
    frame: Buffer,
    parser: Parser,
    queued: Vec<Event>,
    out: Vec<u8>,
    active: bool,
}

impl Session {
    /// Takes over the terminal.
    ///
    /// # Errors
    ///
    /// If standard input is not a terminal or its mode cannot be changed.
    pub fn start(mode: ColorMode) -> io::Result<Self> {
        let terminal = Terminal::open()?;
        let size = terminal.size()?;
        let mut session = Self {
            terminal,
            renderer: Renderer::new(size.cols, size.rows, mode),
            frame: Buffer::new(size.cols, size.rows),
            parser: Parser::new(),
            queued: Vec::new(),
            out: Vec::with_capacity(64 * 1024),
            active: false,
        };
        session.resume()?;
        Ok(session)
    }

    /// The size of the frame.
    #[must_use]
    pub fn size(&self) -> (u16, u16) {
        (self.frame.width(), self.frame.height())
    }

    #[must_use]
    pub fn waker(&self) -> Waker {
        self.terminal.waker()
    }

    #[must_use]
    pub fn color_mode(&self) -> ColorMode {
        self.renderer.mode()
    }

    /// Asks the terminal for its background color and whether it supports synchronized
    /// updates, and waits up to `timeout` for the answers. The primary device attributes
    /// are asked last; every terminal answers them, so their answer ends the wait early.
    /// Other input that arrives meanwhile is kept for [`Session::poll`].
    ///
    /// # Errors
    ///
    /// If writing or reading the terminal fails.
    pub fn query(&mut self, timeout: Duration) -> io::Result<Capabilities> {
        self.terminal.write_all(b"\x1b]11;?\x1b\\\x1b[?2026$p\x1b[c")?;
        let deadline = Instant::now() + timeout;
        let mut capabilities = Capabilities::default();
        let mut buffer = [0u8; 4096];
        let mut events = Vec::new();
        'wait: loop {
            let left = deadline.saturating_duration_since(Instant::now());
            if left.is_zero() {
                break;
            }
            if !self.terminal.wait(Some(left))?.input {
                continue;
            }
            let n = self.terminal.read(&mut buffer)?;
            self.parser.feed(&buffer[..n], &mut events);
            for event in events.drain(..) {
                match event {
                    Event::Reply(Reply::Background(r, g, b)) => capabilities.background = Some((r, g, b)),
                    Event::Reply(Reply::Mode { mode: 2026, state }) => {
                        capabilities.synchronized = Some(matches!(state, 1..=3));
                    }
                    Event::Reply(Reply::Attributes) => break 'wait,
                    other => self.queued.push(other),
                }
            }
        }
        if capabilities.synchronized == Some(false) {
            self.renderer.set_synchronized(false);
        }
        Ok(capabilities)
    }

    /// Waits for input, a resize or a wake-up, at most `timeout` (`None`: no limit). A
    /// resize changes the size of the next frame.
    ///
    /// # Errors
    ///
    /// If the terminal cannot be read.
    pub fn poll(&mut self, timeout: Option<Duration>) -> io::Result<Polled> {
        let mut polled = Polled { events: std::mem::take(&mut self.queued), ..Polled::default() };
        if !polled.events.is_empty() {
            return Ok(polled);
        }
        let wake = self.terminal.wait(timeout)?;
        polled.woken = wake.woken;
        if wake.resized {
            self.check_size()?;
            polled.resized = true;
        }
        if wake.input {
            self.read_input(&mut polled.events)?;
            // A lone ESC: wait briefly for the rest of a sequence, then take it as the key.
            while self.parser.has_pending() {
                if self.terminal.wait(Some(ESCAPE_DELAY))?.input {
                    self.read_input(&mut polled.events)?;
                } else {
                    self.parser.flush(&mut polled.events);
                }
            }
        }
        Ok(polled)
    }

    fn read_input(&mut self, events: &mut Vec<Event>) -> io::Result<()> {
        let mut buffer = [0u8; 8192];
        let n = self.terminal.read(&mut buffer)?;
        if n == 0 {
            return Err(io::Error::new(io::ErrorKind::UnexpectedEof, "the terminal closed"));
        }
        self.parser.feed(&buffer[..n], events);
        Ok(())
    }

    /// Takes the terminal's size for the next frame. Called on resizes; useful after a
    /// suspension too.
    ///
    /// # Errors
    ///
    /// If the terminal reports no size.
    pub fn check_size(&mut self) -> io::Result<()> {
        let size = self.terminal.size()?;
        if (size.cols, size.rows) != self.size() {
            self.frame.resize(size.cols, size.rows);
            self.renderer.invalidate();
        }
        Ok(())
    }

    /// Draws a frame: `draw` paints the whole buffer, which starts blank, and returns where
    /// the cursor should be, if visible. Returns the time spent drawing and rendering.
    ///
    /// # Errors
    ///
    /// If writing to the terminal fails.
    pub fn draw(&mut self, draw: impl FnOnce(&mut Buffer) -> Option<(u16, u16)>) -> io::Result<Duration> {
        let start = Instant::now();
        self.frame.clear();
        let cursor = draw(&mut self.frame);
        self.out.clear();
        self.renderer.render(&self.frame, cursor, &mut self.out);
        let elapsed = start.elapsed();
        // A frame without changes writes nothing at all, not even the synchronization.
        if !self.out.is_empty() && self.out != b"\x1b[?2026h\x1b[?2026l" {
            self.terminal.write_all(&self.out)?;
        }
        Ok(elapsed)
    }

    /// The bytes the last frame wrote, for measuring.
    #[must_use]
    pub fn last_output_len(&self) -> usize {
        self.out.len()
    }

    /// Writes bytes as they are, such as a clipboard sequence.
    ///
    /// # Errors
    ///
    /// If writing fails.
    pub fn write_raw(&mut self, bytes: &[u8]) -> io::Result<()> {
        self.terminal.write_all(bytes)
    }

    /// Gives the terminal back, as before the session, so another program can use it.
    ///
    /// # Errors
    ///
    /// If the terminal cannot be written or its mode restored.
    pub fn suspend(&mut self) -> io::Result<()> {
        if self.active {
            self.active = false;
            self.terminal.write_all(LEAVE)?;
            self.terminal.restore()?;
        }
        Ok(())
    }

    /// Takes the terminal over again after [`Session::suspend`]; the next frame is drawn
    /// in full.
    ///
    /// # Errors
    ///
    /// If the terminal's mode cannot be changed.
    pub fn resume(&mut self) -> io::Result<()> {
        if !self.active {
            self.terminal.enable_raw()?;
            self.terminal.write_all(ENTER)?;
            self.active = true;
            self.renderer.invalidate();
            self.check_size()?;
        }
        Ok(())
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        let _ = self.suspend();
    }
}

/// Makes a panic leave the terminal usable: the hook gives the screen and the terminal's
/// settings back before the message is printed, so the message can be read.
pub fn restore_after_panic() {
    let previous = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let _ = tx0_sys::term::restore_saved();
        let mut stdout = io::stdout();
        let _ = io::Write::write_all(&mut stdout, LEAVE);
        let _ = io::Write::flush(&mut stdout);
        previous(info);
    }));
}
