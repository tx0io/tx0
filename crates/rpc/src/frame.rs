use std::io::{self, BufRead, ErrorKind, Read, Write};

/// Largest message accepted, in bytes. A peer that announces more is treated as broken
/// rather than trusted with that much memory.
pub const MAX_MESSAGE: usize = 64 * 1024 * 1024;

fn invalid(message: impl Into<String>) -> io::Error {
    io::Error::new(ErrorKind::InvalidData, message.into())
}

/// Reads messages framed as in the language server protocol:
///
/// ```text
/// Content-Length: 52\r\n
/// \r\n
/// {"jsonrpc":"2.0","id":1,"method":"initialize",...}
/// ```
///
/// Header names are compared without regard to case, other headers are skipped, and the
/// content must be UTF-8.
#[derive(Debug)]
pub struct HeaderReader<R> {
    inner: R,
}

impl<R: BufRead> HeaderReader<R> {
    pub fn new(inner: R) -> Self {
        Self { inner }
    }

    /// The next message, or `None` when the input ends between messages.
    ///
    /// # Errors
    ///
    /// On malformed headers, a missing or oversized length, input that ends inside a
    /// message, content that is not UTF-8, and errors of the underlying reader.
    pub fn read(&mut self) -> io::Result<Option<String>> {
        let mut length = None;
        let mut first = true;
        loop {
            let mut line = Vec::new();
            let read = Read::take(&mut self.inner, 8 * 1024).read_until(b'\n', &mut line)?;
            if read == 0 {
                return if first { Ok(None) } else { Err(ErrorKind::UnexpectedEof.into()) };
            }
            first = false;
            let line =
                line.strip_suffix(b"\n").ok_or_else(|| invalid("header line too long or unterminated"))?;
            let line = line.strip_suffix(b"\r").unwrap_or(line);
            if line.is_empty() {
                break;
            }
            let line = std::str::from_utf8(line).map_err(|_| invalid("header is not UTF-8"))?;
            let (name, value) =
                line.split_once(':').ok_or_else(|| invalid(format!("malformed header `{line}`")))?;
            if name.trim().eq_ignore_ascii_case("content-length") {
                let value: usize = value
                    .trim()
                    .parse()
                    .map_err(|_| invalid(format!("invalid Content-Length `{}`", value.trim())))?;
                if value > MAX_MESSAGE {
                    return Err(invalid(format!("message of {value} bytes exceeds the limit")));
                }
                length = Some(value);
            }
        }
        let length = length.ok_or_else(|| invalid("missing Content-Length header"))?;
        let mut content = vec![0; length];
        self.inner.read_exact(&mut content)?;
        String::from_utf8(content).map(Some).map_err(|_| invalid("message is not UTF-8"))
    }
}

/// # Errors
///
/// Errors of the writer.
pub fn write_header_framed(out: &mut impl Write, message: &str) -> io::Result<()> {
    write!(out, "Content-Length: {}\r\n\r\n", message.len())?;
    out.write_all(message.as_bytes())?;
    out.flush()
}

/// Reads messages written one per line, as tool servers on standard input and output do.
/// Empty lines are skipped.
#[derive(Debug)]
pub struct LineReader<R> {
    inner: R,
}

impl<R: BufRead> LineReader<R> {
    pub fn new(inner: R) -> Self {
        Self { inner }
    }

    /// The next message, or `None` at the end of the input.
    ///
    /// # Errors
    ///
    /// On lines longer than [`MAX_MESSAGE`], a last line without a newline, content that is
    /// not UTF-8, and errors of the underlying reader.
    pub fn read(&mut self) -> io::Result<Option<String>> {
        loop {
            let mut line = Vec::new();
            let limit = u64::try_from(MAX_MESSAGE).unwrap_or(u64::MAX) + 1;
            let read = Read::take(&mut self.inner, limit).read_until(b'\n', &mut line)?;
            if read == 0 {
                return Ok(None);
            }
            let Some(line) = line.strip_suffix(b"\n") else {
                return Err(if u64::try_from(read).unwrap_or(u64::MAX) >= limit {
                    invalid("message exceeds the limit")
                } else {
                    ErrorKind::UnexpectedEof.into()
                });
            };
            let line = line.strip_suffix(b"\r").unwrap_or(line);
            if line.iter().all(u8::is_ascii_whitespace) {
                continue;
            }
            return String::from_utf8(line.to_vec()).map(Some).map_err(|_| invalid("message is not UTF-8"));
        }
    }
}

/// Writes one message on one line. Our JSON writer never emits a raw newline, since
/// newlines in strings are escaped, so the framing cannot be broken by content.
///
/// # Errors
///
/// Errors of the writer.
pub fn write_line_framed(out: &mut impl Write, message: &str) -> io::Result<()> {
    debug_assert!(!message.contains('\n'), "line-framed messages must not contain newlines");
    out.write_all(message.as_bytes())?;
    out.write_all(b"\n")?;
    out.flush()
}
