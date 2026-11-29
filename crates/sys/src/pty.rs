//! Pseudo-terminals, for testing programs that draw on a terminal.
//!
//! [`Pty::spawn`] starts a command whose standard input, output and error are the terminal
//! side of a new pseudo-terminal, as if a person had started it in a terminal window. The
//! test holds the other side: what it writes, the program reads as keys, and what the
//! program draws, the test reads. Available on Unix.

use std::fs::File;
use std::io::{self, Read, Write};
use std::os::fd::AsRawFd;
use std::os::unix::fs::OpenOptionsExt;
use std::os::unix::process::CommandExt;
use std::path::PathBuf;
use std::process::{Child, Command, ExitStatus, Stdio};
use std::time::{Duration, Instant};

use crate::unix;

unsafe extern "C" {
    fn grantpt(fd: std::ffi::c_int) -> std::ffi::c_int;
    fn unlockpt(fd: std::ffi::c_int) -> std::ffi::c_int;
    fn setsid() -> std::ffi::c_int;
    #[cfg(not(target_os = "macos"))]
    fn ptsname_r(fd: std::ffi::c_int, buf: *mut std::ffi::c_char, len: usize) -> std::ffi::c_int;
    #[cfg(target_os = "macos")]
    fn ptsname(fd: std::ffi::c_int) -> *const std::ffi::c_char;
}

/// A child process attached to a pseudo-terminal.
#[derive(Debug)]
pub struct Pty {
    master: File,
    child: Child,
}

impl Pty {
    /// Starts `command` on a new pseudo-terminal of `cols` by `rows`, as the leader of a
    /// new session whose controlling terminal it is.
    ///
    /// # Errors
    ///
    /// If no pseudo-terminal can be created or the command cannot be started.
    pub fn spawn(command: &mut Command, cols: u16, rows: u16) -> io::Result<Self> {
        let master = std::fs::OpenOptions::new()
            .read(true)
            .write(true)
            .custom_flags(unix::consts::O_NOCTTY)
            .open("/dev/ptmx")?;
        let fd = master.as_raw_fd();
        // SAFETY: `grantpt` and `unlockpt` take the descriptor of the open master only.
        if unsafe { grantpt(fd) } != 0 || unsafe { unlockpt(fd) } != 0 {
            return Err(io::Error::last_os_error());
        }
        let name = terminal_name(fd)?;
        let terminal = std::fs::OpenOptions::new()
            .read(true)
            .write(true)
            .custom_flags(unix::consts::O_NOCTTY)
            .open(name)?;
        // The size is set on the terminal side: macOS refuses it on the master side with
        // ENOTTY until the terminal side is open.
        unix::set_winsize(terminal.as_raw_fd(), unix::Winsize { rows, cols, x_pixels: 0, y_pixels: 0 })?;
        command
            .stdin(Stdio::from(terminal.try_clone()?))
            .stdout(Stdio::from(terminal.try_clone()?))
            .stderr(Stdio::from(terminal));
        // SAFETY: the closure runs between `fork` and `exec` and only makes system calls
        // that are async-signal-safe: `setsid` and `ioctl`. It allocates nothing.
        unsafe {
            command.pre_exec(|| {
                if setsid() < 0 {
                    return Err(io::Error::last_os_error());
                }
                unix::set_controlling_terminal(0)
            });
        }
        let child = command.spawn()?;
        unix::set_nonblocking(fd)?;
        Ok(Self { master, child })
    }

    /// Sends bytes to the program, as typed keys or pasted text.
    ///
    /// # Errors
    ///
    /// If writing fails.
    pub fn write(&mut self, bytes: &[u8]) -> io::Result<()> {
        unix::write_fd(self.master.as_raw_fd(), bytes)?;
        self.master.flush()
    }

    /// Reads what the program wrote: waits up to `timeout` for the first byte, then takes
    /// everything that is available. Returns an empty vector after the timeout and once the
    /// program has closed the terminal.
    ///
    /// # Errors
    ///
    /// If reading fails.
    pub fn read(&mut self, timeout: Duration) -> io::Result<Vec<u8>> {
        let deadline = Instant::now() + timeout;
        let mut out = Vec::new();
        let mut buffer = [0u8; 16 * 1024];
        loop {
            let left = deadline.saturating_duration_since(Instant::now());
            let ready = unix::wait_readable(&[self.master.as_raw_fd()], Some(left))?;
            if !ready[0] {
                if left.is_zero() || !out.is_empty() {
                    return Ok(out);
                }
                continue;
            }
            match self.master.read(&mut buffer) {
                Ok(0) => return Ok(out),
                Ok(n) => {
                    out.extend_from_slice(&buffer[..n]);
                    // Take what follows right away, then return.
                    if n < buffer.len() {
                        let more = unix::wait_readable(&[self.master.as_raw_fd()], Some(Duration::ZERO))?;
                        if !more[0] {
                            return Ok(out);
                        }
                    }
                }
                Err(error) if error.kind() == io::ErrorKind::WouldBlock => {}
                Err(error) if error.kind() == io::ErrorKind::Interrupted => {}
                // Linux reports the end of a closed terminal as an I/O error.
                Err(error) if error.raw_os_error() == Some(5) => return Ok(out),
                Err(error) => return Err(error),
            }
        }
    }

    /// Changes the size of the terminal; the program receives `SIGWINCH`.
    ///
    /// # Errors
    ///
    /// If the size cannot be set.
    pub fn resize(&mut self, cols: u16, rows: u16) -> io::Result<()> {
        unix::set_winsize(self.master.as_raw_fd(), unix::Winsize { rows, cols, x_pixels: 0, y_pixels: 0 })
    }

    /// The exit status, if the program has ended.
    ///
    /// # Errors
    ///
    /// If the status cannot be queried.
    pub fn try_wait(&mut self) -> io::Result<Option<ExitStatus>> {
        self.child.try_wait()
    }

    /// Ends the program if it still runs.
    ///
    /// # Errors
    ///
    /// If it cannot be killed or waited for.
    pub fn kill(&mut self) -> io::Result<()> {
        if self.child.try_wait()?.is_none() {
            self.child.kill()?;
            self.child.wait()?;
        }
        Ok(())
    }
}

impl Drop for Pty {
    fn drop(&mut self) {
        let _ = self.kill();
    }
}

#[cfg(not(target_os = "macos"))]
fn terminal_name(fd: std::ffi::c_int) -> io::Result<PathBuf> {
    let mut buffer = [0 as std::ffi::c_char; 128];
    // SAFETY: the pointer and length describe `buffer`; on success it holds a
    // NUL-terminated string.
    let result = unsafe { ptsname_r(fd, buffer.as_mut_ptr(), buffer.len()) };
    if result != 0 {
        return Err(io::Error::from_raw_os_error(result));
    }
    // SAFETY: `ptsname_r` succeeded, so the buffer holds a NUL-terminated string.
    let name = unsafe { std::ffi::CStr::from_ptr(buffer.as_ptr()) };
    Ok(PathBuf::from(name.to_string_lossy().into_owned()))
}

#[cfg(target_os = "macos")]
fn terminal_name(fd: std::ffi::c_int) -> io::Result<PathBuf> {
    // SAFETY: `ptsname` returns a pointer to a static NUL-terminated string or null. The
    // string is copied at once; tests that open terminals concurrently may race on it,
    // which only gives a wrong name and a failed open.
    let name = unsafe { ptsname(fd) };
    if name.is_null() {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: not null, and NUL-terminated as documented.
    let name = unsafe { std::ffi::CStr::from_ptr(name) };
    Ok(PathBuf::from(name.to_string_lossy().into_owned()))
}
