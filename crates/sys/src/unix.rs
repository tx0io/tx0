//! Calls into the C library of Unix systems that the terminal and the pseudo-terminal code
//! share. Each function here is safe to call; the `unsafe` blocks state why.

use std::ffi::{c_int, c_ulong, c_void};
use std::io;
use std::time::Duration;

#[cfg(any(target_os = "linux", target_os = "android"))]
pub(crate) mod consts {
    pub(crate) const TIOCGWINSZ: super::Request = 0x5413;
    pub(crate) const TIOCSWINSZ: super::Request = 0x5414;
    pub(crate) const TIOCSCTTY: super::Request = 0x540E;
    pub(crate) const O_NONBLOCK: super::c_int = 0o4000;
    pub(crate) const O_NOCTTY: super::c_int = 0o400;
}

#[cfg(not(any(target_os = "linux", target_os = "android")))]
pub(crate) mod consts {
    // The values of macOS and the BSDs, which agree on these.
    pub(crate) const TIOCGWINSZ: super::Request = 0x4008_7468;
    pub(crate) const TIOCSWINSZ: super::Request = 0x8008_7467;
    pub(crate) const TIOCSCTTY: super::Request = 0x2000_7461;
    pub(crate) const O_NONBLOCK: super::c_int = 0x4;
    pub(crate) const O_NOCTTY: super::c_int = 0x20000;
}

pub(crate) const SIGWINCH: c_int = 28;
const F_GETFL: c_int = 3;
const F_SETFL: c_int = 4;
const F_SETFD: c_int = 2;
const FD_CLOEXEC: c_int = 1;
pub(crate) const TCSANOW: c_int = 0;

/// The type of the request argument of `ioctl`: `int` in musl, `unsigned long` elsewhere.
#[cfg(target_env = "musl")]
pub(crate) type Request = c_int;
#[cfg(not(target_env = "musl"))]
pub(crate) type Request = c_ulong;

/// `struct winsize`, the same on every Unix.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Winsize {
    pub(crate) rows: u16,
    pub(crate) cols: u16,
    pub(crate) x_pixels: u16,
    pub(crate) y_pixels: u16,
}

/// Room for a `struct termios` of any supported system (60 bytes on Linux, 72 on macOS).
/// The bytes are only ever read and written by the C library, never interpreted here.
#[repr(C, align(8))]
#[derive(Clone, Copy)]
pub(crate) struct Termios([u8; 256]);

impl std::fmt::Debug for Termios {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Termios")
    }
}

unsafe extern "C" {
    fn read(fd: c_int, buf: *mut c_void, count: usize) -> isize;
    fn write(fd: c_int, buf: *const c_void, count: usize) -> isize;
    fn pipe(fds: *mut c_int) -> c_int;
    fn close(fd: c_int) -> c_int;
    fn fcntl(fd: c_int, cmd: c_int, ...) -> c_int;
    fn ioctl(fd: c_int, request: Request, ...) -> c_int;
    fn tcgetattr(fd: c_int, termios: *mut Termios) -> c_int;
    fn tcsetattr(fd: c_int, when: c_int, termios: *const Termios) -> c_int;
    fn cfmakeraw(termios: *mut Termios);
    fn isatty(fd: c_int) -> c_int;
    #[cfg(not(target_os = "macos"))]
    fn poll(fds: *mut PollFd, count: c_ulong, timeout: c_int) -> c_int;
    #[cfg(target_os = "macos")]
    fn select(
        nfds: c_int,
        read: *mut FdSet,
        write: *mut FdSet,
        error: *mut FdSet,
        timeout: *mut Timeval,
    ) -> c_int;
}

fn check(result: c_int) -> io::Result<c_int> {
    if result < 0 { Err(io::Error::last_os_error()) } else { Ok(result) }
}

/// Reads what is available, retrying when a signal interrupts the call.
pub(crate) fn read_fd(fd: c_int, buffer: &mut [u8]) -> io::Result<usize> {
    loop {
        // SAFETY: the pointer and length describe `buffer`, which is valid for writes.
        let n = unsafe { read(fd, buffer.as_mut_ptr().cast(), buffer.len()) };
        if n >= 0 {
            return Ok(n.cast_unsigned());
        }
        let error = io::Error::last_os_error();
        if error.kind() != io::ErrorKind::Interrupted {
            return Err(error);
        }
    }
}

/// Writes all of `bytes`, waiting while the descriptor is full.
pub(crate) fn write_fd(fd: c_int, mut bytes: &[u8]) -> io::Result<()> {
    while !bytes.is_empty() {
        // SAFETY: the pointer and length describe `bytes`, which is valid for reads.
        let n = unsafe { write(fd, bytes.as_ptr().cast(), bytes.len()) };
        if n < 0 {
            let error = io::Error::last_os_error();
            match error.kind() {
                io::ErrorKind::Interrupted => continue,
                io::ErrorKind::WouldBlock => {
                    wait_writable(fd);
                    continue;
                }
                _ => return Err(error),
            }
        }
        bytes = &bytes[n.cast_unsigned()..];
    }
    Ok(())
}

fn wait_writable(_fd: c_int) {
    std::thread::sleep(Duration::from_millis(1));
}

/// Writes one byte without blocking and without touching `errno`, for signal handlers.
/// A full pipe already holds a wake-up, so losing the byte loses nothing.
pub(crate) fn signal_safe_write_byte(fd: c_int) {
    let byte = 1u8;
    let saved = errno();
    // SAFETY: `write` is async-signal-safe and reads one byte from a live local.
    unsafe { write(fd, (&raw const byte).cast(), 1) };
    set_errno(saved);
}

#[cfg(any(target_os = "linux", target_os = "android"))]
unsafe extern "C" {
    fn __errno_location() -> *mut c_int;
}

#[cfg(any(target_os = "macos", target_os = "ios", target_os = "freebsd"))]
unsafe extern "C" {
    #[link_name = "__error"]
    fn __errno_location() -> *mut c_int;
}

fn errno() -> c_int {
    // SAFETY: the C library returns a valid pointer to this thread's `errno`.
    unsafe { *__errno_location() }
}

fn set_errno(value: c_int) {
    // SAFETY: as in `errno`; the location is writable.
    unsafe { *__errno_location() = value };
}

/// A pipe whose ends are non-blocking and closed on `exec`: (read end, write end).
pub(crate) fn nonblocking_pipe() -> io::Result<(c_int, c_int)> {
    let mut fds = [0 as c_int; 2];
    // SAFETY: `fds` has room for the two descriptors `pipe` writes.
    check(unsafe { pipe(fds.as_mut_ptr()) })?;
    for fd in fds {
        set_nonblocking(fd)?;
        // SAFETY: `fd` was just created; `F_SETFD` takes an integer argument.
        check(unsafe { fcntl(fd, F_SETFD, FD_CLOEXEC) })?;
    }
    Ok((fds[0], fds[1]))
}

pub(crate) fn set_nonblocking(fd: c_int) -> io::Result<()> {
    // SAFETY: `F_GETFL` takes no argument and `F_SETFL` an integer; neither takes pointers.
    let flags = check(unsafe { fcntl(fd, F_GETFL) })?;
    // SAFETY: as above.
    check(unsafe { fcntl(fd, F_SETFL, flags | consts::O_NONBLOCK) })?;
    Ok(())
}

pub(crate) fn close_fd(fd: c_int) {
    // SAFETY: callers pass descriptors they own and never use again.
    unsafe { close(fd) };
}

/// Reads and discards everything a non-blocking descriptor holds.
pub(crate) fn drain(fd: c_int) {
    let mut buffer = [0u8; 64];
    while matches!(read_fd(fd, &mut buffer), Ok(n) if n > 0) {}
}

pub(crate) fn is_terminal(fd: c_int) -> bool {
    // SAFETY: `isatty` takes no pointers.
    unsafe { isatty(fd) == 1 }
}

pub(crate) fn get_winsize(fd: c_int) -> io::Result<Winsize> {
    let mut size = Winsize::default();
    // SAFETY: `TIOCGWINSZ` writes one `struct winsize` to the pointer, which is valid.
    check(unsafe { ioctl(fd, consts::TIOCGWINSZ, &raw mut size) })?;
    Ok(size)
}

pub(crate) fn set_winsize(fd: c_int, size: Winsize) -> io::Result<()> {
    // SAFETY: `TIOCSWINSZ` reads one `struct winsize` from the pointer, which is valid.
    check(unsafe { ioctl(fd, consts::TIOCSWINSZ, &raw const size) })?;
    Ok(())
}

/// Makes the terminal `fd` the controlling terminal of the calling process, which must
/// lead a session without one. Async-signal-safe, for use between `fork` and `exec`.
pub(crate) fn set_controlling_terminal(fd: c_int) -> io::Result<()> {
    // SAFETY: `TIOCSCTTY` takes an integer argument and no pointers.
    check(unsafe { ioctl(fd, consts::TIOCSCTTY, 0 as c_int) })?;
    Ok(())
}

pub(crate) fn get_termios(fd: c_int) -> io::Result<Termios> {
    let mut termios = Termios([0; 256]);
    // SAFETY: the buffer is larger than `struct termios` on every supported system.
    check(unsafe { tcgetattr(fd, &raw mut termios) })?;
    Ok(termios)
}

pub(crate) fn set_termios(fd: c_int, termios: &Termios) -> io::Result<()> {
    // SAFETY: `termios` was filled by `tcgetattr` and possibly changed by `cfmakeraw`.
    check(unsafe { tcsetattr(fd, TCSANOW, termios) })?;
    Ok(())
}

/// The settings of `termios` changed to raw input: no echo, no line editing, no signals
/// from keys, no output processing, and reads that return after one byte.
pub(crate) fn make_raw(mut termios: Termios) -> Termios {
    // SAFETY: `termios` holds what `tcgetattr` wrote.
    unsafe { cfmakeraw(&raw mut termios) };
    termios
}

#[cfg(not(target_os = "macos"))]
#[repr(C)]
struct PollFd {
    fd: c_int,
    events: std::ffi::c_short,
    revents: std::ffi::c_short,
}

#[cfg(not(target_os = "macos"))]
const POLLIN: std::ffi::c_short = 0x1;

/// Waits until one of `fds` can be read, or `timeout` passes, and says which can. A
/// descriptor whose other side is closed counts as readable: reading it reports the end.
#[cfg(not(target_os = "macos"))]
pub(crate) fn wait_readable(fds: &[c_int], timeout: Option<Duration>) -> io::Result<Vec<bool>> {
    let mut polled: Vec<PollFd> = fds.iter().map(|&fd| PollFd { fd, events: POLLIN, revents: 0 }).collect();
    let timeout = timeout.map_or(-1, |t| c_int::try_from(t.as_millis()).unwrap_or(c_int::MAX));
    // SAFETY: the pointer and count describe `polled`, which lives across the call.
    let result = unsafe { poll(polled.as_mut_ptr(), polled.len() as c_ulong, timeout) };
    if result < 0 {
        let error = io::Error::last_os_error();
        // A signal, such as a resize, ends the wait; the caller looks at what is ready.
        if error.kind() == io::ErrorKind::Interrupted {
            return Ok(vec![false; fds.len()]);
        }
        return Err(error);
    }
    // Hang-ups, errors and invalid descriptors count too: reading reports them.
    Ok(polled.iter().map(|p| p.revents != 0).collect())
}

/// `fd_set` of macOS: 1024 bits in 32-bit words.
#[cfg(target_os = "macos")]
#[repr(C)]
struct FdSet([i32; 32]);

#[cfg(target_os = "macos")]
#[repr(C)]
struct Timeval {
    seconds: i64,
    microseconds: i32,
}

/// As above. macOS's `poll` does not support devices, terminals among them, so this uses
/// `select`, which does.
#[cfg(target_os = "macos")]
pub(crate) fn wait_readable(fds: &[c_int], timeout: Option<Duration>) -> io::Result<Vec<bool>> {
    let mut set = FdSet([0; 32]);
    let mut highest = 0;
    for &fd in fds {
        let fd = usize::try_from(fd)
            .ok()
            .filter(|&fd| fd < 1024)
            .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "descriptor too large for select"))?;
        set.0[fd / 32] |= 1 << (fd % 32);
        highest = highest.max(fd + 1);
    }
    let mut time = timeout.map(|t| Timeval {
        seconds: i64::try_from(t.as_secs()).unwrap_or(i64::MAX),
        microseconds: i32::try_from(t.subsec_micros()).unwrap_or(0),
    });
    let time_ptr = time.as_mut().map_or(std::ptr::null_mut(), |t| &raw mut *t);
    // SAFETY: `set` and `time` outlive the call; null pointers are allowed for the sets
    // and the timeout that are not used.
    let result = unsafe {
        select(
            c_int::try_from(highest).unwrap_or(0),
            &raw mut set,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            time_ptr,
        )
    };
    if result < 0 {
        let error = io::Error::last_os_error();
        if error.kind() == io::ErrorKind::Interrupted {
            return Ok(vec![false; fds.len()]);
        }
        return Err(error);
    }
    Ok(fds
        .iter()
        .map(|&fd| {
            let fd = fd.cast_unsigned() as usize;
            set.0[fd / 32] & (1 << (fd % 32)) != 0
        })
        .collect())
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::{
        close_fd, drain, nonblocking_pipe, read_fd, signal_safe_write_byte, wait_readable, write_fd,
    };

    /// A write larger than the pipe holds waits for the reader instead of failing or
    /// losing bytes, though the pipe does not block.
    #[test]
    fn a_full_pipe_is_written_completely_as_the_reader_drains_it() {
        let (read, write) = nonblocking_pipe().unwrap();
        let bytes: Vec<u8> =
            (0..1_000_000u32).map(|i| i.to_le_bytes()[0] ^ (i >> 8).to_le_bytes()[0]).collect();
        let expected = bytes.clone();
        let writer = std::thread::spawn(move || {
            write_fd(write, &bytes).unwrap();
            close_fd(write);
        });
        let mut got = Vec::new();
        let mut buffer = [0u8; 8192];
        loop {
            wait_readable(&[read], Some(Duration::from_secs(10))).unwrap();
            match read_fd(read, &mut buffer) {
                Ok(0) => break,
                Ok(n) => got.extend_from_slice(&buffer[..n]),
                Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {}
                Err(error) => panic!("{error}"),
            }
        }
        writer.join().unwrap();
        close_fd(read);
        assert_eq!(got.len(), expected.len());
        assert!(got == expected, "the bytes arrive in order");
    }

    #[test]
    fn wake_up_bytes_never_block_and_drain_empties_the_pipe() {
        let (read, write) = nonblocking_pipe().unwrap();
        // Far more than a pipe holds: the extra bytes are dropped, never waited for.
        for _ in 0..200_000 {
            signal_safe_write_byte(write);
        }
        assert_eq!(wait_readable(&[read], Some(Duration::ZERO)).unwrap(), [true]);
        drain(read);
        assert_eq!(wait_readable(&[read], Some(Duration::ZERO)).unwrap(), [false]);
        let mut buffer = [0u8; 4];
        assert_eq!(read_fd(read, &mut buffer).unwrap_err().kind(), std::io::ErrorKind::WouldBlock);
        close_fd(read);
        close_fd(write);
    }
}
