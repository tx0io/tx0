//! The terminal a program runs in: raw input, its size, resizes, and waiting for input.
//!
//! [`Terminal`] reads standard input and writes standard output. Raw mode turns off echo,
//! line editing and the keys that send signals, so every key reaches the program; it is
//! undone by [`Terminal::restore`] and when the value is dropped. A resize is reported by
//! [`Terminal::wait`], and other threads can end a wait through a [`Waker`], which is how a
//! program that also waits for other work keeps an idle terminal at no cost.
//!
//! On Unix this uses termios and `SIGWINCH`. On other systems [`Terminal::open`] returns
//! [`std::io::ErrorKind::Unsupported`].

use std::io;
use std::time::Duration;

/// Columns and rows of a terminal.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct Size {
    pub cols: u16,
    pub rows: u16,
}

/// Why [`Terminal::wait`] returned. Several may be true at once; none is after a timeout.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct Wake {
    /// Standard input can be read without blocking.
    pub input: bool,
    /// The window changed its size.
    pub resized: bool,
    /// A [`Waker`] was called.
    pub woken: bool,
}

impl Wake {
    #[must_use]
    pub fn any(self) -> bool {
        self.input || self.resized || self.woken
    }
}

/// Ends a [`Terminal::wait`] from another thread.
#[derive(Clone, Debug)]
pub struct Waker(std::sync::Arc<imp::Pipe>);

impl Waker {
    /// Makes the current or the next wait return with [`Wake::woken`]. Wake-ups that come
    /// before the wait returns are merged into one.
    pub fn wake(&self) {
        self.0.wake();
    }
}

/// The terminal of standard input and output.
#[derive(Debug)]
pub struct Terminal {
    inner: imp::Terminal,
    waker: Waker,
}

impl Terminal {
    /// Takes over the terminal of standard input and output, without changing its mode.
    ///
    /// # Errors
    ///
    /// If standard input is not a terminal, or the system offers no terminal interface.
    pub fn open() -> io::Result<Self> {
        let inner = imp::Terminal::open()?;
        let waker = Waker(std::sync::Arc::new(imp::Pipe::new()?));
        Ok(Self { inner, waker })
    }

    /// Turns on raw mode. Calling it again does nothing.
    ///
    /// # Errors
    ///
    /// If the terminal settings cannot be read or changed.
    pub fn enable_raw(&mut self) -> io::Result<()> {
        self.inner.enable_raw()
    }

    /// Restores the settings from before [`Terminal::enable_raw`]. Calling it again, or
    /// without raw mode, does nothing.
    ///
    /// # Errors
    ///
    /// If the settings cannot be written back.
    pub fn restore(&mut self) -> io::Result<()> {
        self.inner.restore()
    }

    /// The current size of the window.
    ///
    /// # Errors
    ///
    /// If the terminal does not report one.
    pub fn size(&self) -> io::Result<Size> {
        self.inner.size()
    }

    #[must_use]
    pub fn waker(&self) -> Waker {
        self.waker.clone()
    }

    /// Blocks until input arrives, the window is resized, a waker is called, or `timeout`
    /// passes. `None` waits without a limit, which costs nothing while nothing happens.
    ///
    /// # Errors
    ///
    /// If the system call fails for another reason than a signal.
    pub fn wait(&mut self, timeout: Option<Duration>) -> io::Result<Wake> {
        self.inner.wait(&self.waker.0, timeout)
    }

    /// Stops waiting for input: after the end of the input, or a terminal that went away,
    /// [`Terminal::wait`] would otherwise report input at once, again and again. Resizes
    /// and wakers still end a wait.
    pub fn close_input(&mut self) {
        self.inner.close_input();
    }

    /// Reads the input that is available, at most `buffer.len()` bytes. Blocks if there is
    /// none, so call it after [`Terminal::wait`] reported input. Returns 0 at the end of
    /// the input.
    ///
    /// # Errors
    ///
    /// If reading fails.
    pub fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        self.inner.read(buffer)
    }

    /// Writes all of `bytes` to standard output, unbuffered.
    ///
    /// # Errors
    ///
    /// If writing fails.
    pub fn write_all(&mut self, bytes: &[u8]) -> io::Result<()> {
        self.inner.write_all(bytes)
    }
}

impl Drop for Terminal {
    fn drop(&mut self) {
        let _ = self.inner.restore();
    }
}

/// Restores the settings from before raw mode, if a [`Terminal`] changed them. For panic
/// hooks, which run before the terminal value is dropped.
///
/// # Errors
///
/// If the settings cannot be written back.
pub fn restore_saved() -> io::Result<()> {
    imp::restore_saved()
}

/// Whether standard input and standard output are both terminals.
#[must_use]
pub fn is_interactive() -> bool {
    imp::is_interactive()
}

/// The width in columns of the terminal that standard error is, else of the one standard
/// output is; `None` when neither is a terminal or the terminal reports no size.
#[must_use]
pub fn columns() -> Option<u16> {
    imp::columns()
}

#[cfg(unix)]
mod imp {
    use std::ffi::c_int;
    use std::io;
    use std::sync::atomic::{AtomicI32, Ordering};
    use std::sync::{Mutex, OnceLock};
    use std::time::{Duration, Instant};

    use super::{Size, Wake};
    use crate::unix;

    const INPUT: c_int = 0;
    const OUTPUT: c_int = 1;

    unsafe extern "C" {
        fn signal(signal: c_int, handler: usize) -> usize;
    }

    /// The write end of the pipe the resize handler writes to, or -1 before it exists.
    static RESIZE_WRITE: AtomicI32 = AtomicI32::new(-1);
    /// The read end of that pipe. The pipe lives as long as the process, so the handler
    /// can never write to a descriptor that was closed and reused.
    static RESIZE_READ: OnceLock<c_int> = OnceLock::new();

    extern "C" fn on_resize(_: c_int) {
        let fd = RESIZE_WRITE.load(Ordering::Relaxed);
        if fd >= 0 {
            unix::signal_safe_write_byte(fd);
        }
    }

    fn resize_pipe() -> io::Result<c_int> {
        if let Some(&fd) = RESIZE_READ.get() {
            return Ok(fd);
        }
        let (read, write) = unix::nonblocking_pipe()?;
        if RESIZE_READ.set(read).is_err() {
            // Another thread was first; use its pipe.
            unix::close_fd(read);
            unix::close_fd(write);
            return Ok(*RESIZE_READ.get().expect("set by the other thread"));
        }
        RESIZE_WRITE.store(write, Ordering::Relaxed);
        // SAFETY: `on_resize` only loads an atomic and calls `write`, which are
        // async-signal-safe, so it may run at any point of any thread.
        unsafe { signal(unix::SIGWINCH, on_resize as extern "C" fn(c_int) as usize) };
        Ok(read)
    }

    #[derive(Debug)]
    pub(super) struct Pipe {
        read: c_int,
        write: c_int,
    }

    impl Pipe {
        pub(super) fn new() -> io::Result<Self> {
            let (read, write) = unix::nonblocking_pipe()?;
            Ok(Self { read, write })
        }

        pub(super) fn wake(&self) {
            unix::signal_safe_write_byte(self.write);
        }
    }

    impl Drop for Pipe {
        fn drop(&mut self) {
            unix::close_fd(self.read);
            unix::close_fd(self.write);
        }
    }

    /// The settings from before raw mode. Kept outside the terminal value so that a panic
    /// hook can restore them before the message is printed.
    static SAVED: Mutex<Option<unix::Termios>> = Mutex::new(None);

    pub(super) fn restore_saved() -> io::Result<()> {
        let mut saved = SAVED.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        if let Some(settings) = saved.take() {
            unix::set_termios(INPUT, &settings)?;
        }
        Ok(())
    }

    #[derive(Debug)]
    pub(super) struct Terminal {
        resize: c_int,
        /// The descriptor input is read from, or -1 once it is closed.
        input: c_int,
    }

    impl Terminal {
        pub(super) fn open() -> io::Result<Self> {
            if !unix::is_terminal(INPUT) {
                return Err(io::Error::other("standard input is not a terminal"));
            }
            Ok(Self { resize: resize_pipe()?, input: INPUT })
        }

        /// A terminal that reads its input from `input`, for tests.
        #[cfg(test)]
        pub(super) fn reading(input: c_int) -> io::Result<Self> {
            Ok(Self { resize: resize_pipe()?, input })
        }

        pub(super) fn close_input(&mut self) {
            self.input = -1;
        }

        #[allow(clippy::unused_self)]
        pub(super) fn enable_raw(&mut self) -> io::Result<()> {
            let mut saved = SAVED.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
            if saved.is_none() {
                let settings = unix::get_termios(INPUT)?;
                unix::set_termios(INPUT, &unix::make_raw(settings))?;
                *saved = Some(settings);
            }
            Ok(())
        }

        #[allow(clippy::unused_self)]
        pub(super) fn restore(&mut self) -> io::Result<()> {
            restore_saved()
        }

        #[allow(clippy::unused_self)]
        pub(super) fn size(&self) -> io::Result<Size> {
            let size = unix::get_winsize(OUTPUT).or_else(|_| unix::get_winsize(INPUT))?;
            if size.cols == 0 || size.rows == 0 {
                return Err(io::Error::other("the terminal reports no size"));
            }
            Ok(Size { cols: size.cols, rows: size.rows })
        }

        pub(super) fn wait(&mut self, waker: &Pipe, timeout: Option<Duration>) -> io::Result<Wake> {
            let deadline = timeout.map(|t| Instant::now() + t);
            loop {
                let left = deadline.map(|d| d.saturating_duration_since(Instant::now()));
                let wake = if self.input >= 0 {
                    let ready = unix::wait_readable(&[self.input, self.resize, waker.read], left)?;
                    Wake { input: ready[0], resized: ready[1], woken: ready[2] }
                } else {
                    let ready = unix::wait_readable(&[self.resize, waker.read], left)?;
                    Wake { input: false, resized: ready[0], woken: ready[1] }
                };
                if wake.resized {
                    unix::drain(self.resize);
                }
                if wake.woken {
                    unix::drain(waker.read);
                }
                // An interrupted wait reports nothing; wait again for what is left of it.
                if wake.any() || left.is_some_and(|l| l.is_zero()) {
                    return Ok(wake);
                }
            }
        }

        pub(super) fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
            if self.input < 0 {
                return Ok(0);
            }
            unix::read_fd(self.input, buffer)
        }

        #[allow(clippy::unused_self)]
        pub(super) fn write_all(&mut self, bytes: &[u8]) -> io::Result<()> {
            unix::write_fd(OUTPUT, bytes)
        }
    }

    pub(super) fn is_interactive() -> bool {
        unix::is_terminal(INPUT) && unix::is_terminal(OUTPUT)
    }

    pub(super) fn columns() -> Option<u16> {
        [2, OUTPUT]
            .into_iter()
            .filter_map(|fd| unix::get_winsize(fd).ok())
            .map(|size| size.cols)
            .find(|&cols| cols > 0)
    }
}

#[cfg(not(unix))]
mod imp {
    use std::io;
    use std::time::Duration;

    use super::{Size, Wake};

    fn unsupported() -> io::Error {
        io::Error::new(io::ErrorKind::Unsupported, "the terminal interface is available on Unix only")
    }

    #[derive(Debug)]
    pub(super) struct Pipe;

    impl Pipe {
        pub(super) fn new() -> io::Result<Self> {
            Err(unsupported())
        }

        #[allow(clippy::unused_self)]
        pub(super) fn wake(&self) {}
    }

    #[derive(Debug)]
    pub(super) struct Terminal;

    #[allow(clippy::unused_self, clippy::unnecessary_wraps)]
    impl Terminal {
        pub(super) fn open() -> io::Result<Self> {
            Err(unsupported())
        }

        pub(super) fn close_input(&mut self) {}

        pub(super) fn enable_raw(&mut self) -> io::Result<()> {
            Err(unsupported())
        }

        pub(super) fn restore(&mut self) -> io::Result<()> {
            Ok(())
        }

        pub(super) fn size(&self) -> io::Result<Size> {
            Err(unsupported())
        }

        pub(super) fn wait(&mut self, _: &Pipe, _: Option<Duration>) -> io::Result<Wake> {
            Err(unsupported())
        }

        pub(super) fn read(&mut self, _: &mut [u8]) -> io::Result<usize> {
            Err(unsupported())
        }

        pub(super) fn write_all(&mut self, _: &[u8]) -> io::Result<()> {
            Err(unsupported())
        }
    }

    pub(super) fn is_interactive() -> bool {
        false
    }

    pub(super) fn columns() -> Option<u16> {
        None
    }

    #[allow(clippy::unnecessary_wraps)]
    pub(super) fn restore_saved() -> io::Result<()> {
        Ok(())
    }
}

#[cfg(all(test, unix))]
mod tests {
    use std::time::Duration;

    use super::{Terminal, Waker, imp};
    use crate::unix;

    #[test]
    fn closed_input_no_longer_ends_a_wait() {
        let (read, write) = unix::nonblocking_pipe().unwrap();
        // The other end is gone: the input is at its end, and readable at once forever.
        unix::close_fd(write);
        let mut terminal = Terminal {
            inner: imp::Terminal::reading(read).unwrap(),
            waker: Waker(std::sync::Arc::new(imp::Pipe::new().unwrap())),
        };
        let wake = terminal.wait(Some(Duration::from_secs(5))).unwrap();
        assert!(wake.input);
        assert_eq!(terminal.read(&mut [0; 8]).unwrap(), 0);
        terminal.close_input();
        let wake = terminal.wait(Some(Duration::from_millis(50))).unwrap();
        assert!(!wake.any(), "{wake:?}");
        terminal.waker().wake();
        let wake = terminal.wait(Some(Duration::from_secs(5))).unwrap();
        assert!(wake.woken && !wake.input, "{wake:?}");
        unix::close_fd(read);
    }

    #[test]
    fn wake_ups_before_a_wait_are_merged_and_a_quiet_wait_times_out() {
        let (read, write) = unix::nonblocking_pipe().unwrap();
        let mut terminal = Terminal {
            inner: imp::Terminal::reading(read).unwrap(),
            waker: Waker(std::sync::Arc::new(imp::Pipe::new().unwrap())),
        };
        let start = std::time::Instant::now();
        let wake = terminal.wait(Some(Duration::from_millis(80))).unwrap();
        assert_eq!(wake, super::Wake::default(), "nothing happened");
        assert!(!wake.any());
        assert!(start.elapsed() >= Duration::from_millis(60), "the wait lasts its timeout");

        let waker = terminal.waker();
        for _ in 0..5 {
            waker.wake();
        }
        let wake = terminal.wait(Some(Duration::from_secs(5))).unwrap();
        assert!(wake.woken && !wake.input && wake.any(), "{wake:?}");
        let wake = terminal.wait(Some(Duration::ZERO)).unwrap();
        assert!(!wake.woken, "five wake-ups end one wait: {wake:?}");

        unix::write_fd(write, b"k").unwrap();
        let wake = terminal.wait(None).unwrap();
        assert!(wake.input && !wake.woken, "{wake:?}");
        let mut buffer = [0; 4];
        assert_eq!(terminal.read(&mut buffer).unwrap(), 1);
        assert_eq!(buffer[0], b'k');
        unix::close_fd(write);
        unix::close_fd(read);
    }
}
