//! Writing JSON.
//!
//! Output is compact, keys are written in the order given, and strings are escaped as RFC
//! 8259 requires: quotes, backslashes and control characters, nothing else. Equal values
//! therefore always give equal bytes.

use std::fmt::Write as _;

/// Builds a JSON document into a string.
#[derive(Debug, Default)]
pub struct Writer {
    out: String,
    /// One entry per open container.
    open: Vec<Slot>,
}

/// What the next write in a container is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Slot {
    First,
    Next,
    /// The value of a key that was just written.
    Value,
}

impl Writer {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// A writer that appends to `out`, so that many small documents can share one buffer.
    #[must_use]
    pub fn appending(out: String) -> Self {
        Self { out, open: Vec::new() }
    }

    #[must_use]
    pub fn finish(self) -> String {
        debug_assert!(self.open.is_empty(), "unclosed container");
        self.out
    }

    /// Hands the text written since the last call to `out` and forgets it; containers that
    /// are open stay open. A large document goes to a stream this way piece by piece, and
    /// one writer serves many small documents without allocating for each.
    ///
    /// # Errors
    ///
    /// Errors of `out`.
    pub fn drain_to(&mut self, out: &mut dyn std::fmt::Write) -> std::fmt::Result {
        out.write_str(&self.out)?;
        self.out.clear();
        Ok(())
    }

    /// Writes a comma if the element being started is not the first of its container.
    fn separate(&mut self) {
        if let Some(slot) = self.open.last_mut() {
            if *slot == Slot::Next {
                self.out.push(',');
            }
            *slot = Slot::Next;
        }
    }

    pub fn begin_object(&mut self) -> &mut Self {
        self.separate();
        self.out.push('{');
        self.open.push(Slot::First);
        self
    }

    pub fn end_object(&mut self) -> &mut Self {
        self.open.pop();
        self.out.push('}');
        self
    }

    pub fn begin_array(&mut self) -> &mut Self {
        self.separate();
        self.out.push('[');
        self.open.push(Slot::First);
        self
    }

    pub fn end_array(&mut self) -> &mut Self {
        self.open.pop();
        self.out.push(']');
        self
    }

    /// Writes a key; the next call writes its value.
    pub fn key(&mut self, key: &str) -> &mut Self {
        self.separate();
        escape_into(&mut self.out, key);
        self.out.push(':');
        if let Some(slot) = self.open.last_mut() {
            *slot = Slot::Value;
        }
        self
    }

    pub fn string(&mut self, value: &str) -> &mut Self {
        self.separate();
        escape_into(&mut self.out, value);
        self
    }

    pub fn number(&mut self, value: u64) -> &mut Self {
        self.separate();
        push_decimal(&mut self.out, value);
        self
    }

    pub fn boolean(&mut self, value: bool) -> &mut Self {
        self.separate();
        self.out.push_str(if value { "true" } else { "false" });
        self
    }

    pub fn null(&mut self) -> &mut Self {
        self.separate();
        self.out.push_str("null");
        self
    }

    /// Any value, objects with their keys in the order they have.
    pub fn value(&mut self, value: &crate::Value) -> &mut Self {
        match value {
            crate::Value::Null => self.null(),
            crate::Value::Bool(b) => self.boolean(*b),
            crate::Value::Number(n) => {
                self.separate();
                self.out.push_str(n.as_str());
                self
            }
            crate::Value::String(s) => self.string(s),
            crate::Value::Array(items) => {
                self.begin_array();
                for item in items {
                    self.value(item);
                }
                self.end_array()
            }
            crate::Value::Object(members) => {
                self.begin_object();
                for (key, item) in members {
                    self.key(key).value(item);
                }
                self.end_object()
            }
        }
    }

    /// A value that is already JSON, such as the output of another writer. It is written as
    /// it is, so it must be one valid JSON value.
    pub fn raw(&mut self, json: &str) -> &mut Self {
        self.separate();
        self.out.push_str(json);
        self
    }

    pub fn signed(&mut self, value: i64) -> &mut Self {
        self.separate();
        let _ = write!(self.out, "{value}");
        self
    }

    /// `"key": "value"`.
    pub fn field(&mut self, key: &str, value: &str) -> &mut Self {
        self.key(key).string(value)
    }

    /// `"key": number`.
    pub fn field_number(&mut self, key: &str, value: u64) -> &mut Self {
        self.key(key).number(value)
    }
}

/// The decimal digits of `value`, without a temporary string.
fn push_decimal(out: &mut String, mut value: u64) {
    let mut digits = [0u8; 20];
    let mut at = digits.len();
    loop {
        at -= 1;
        digits[at] = b'0' + u8::try_from(value % 10).unwrap_or(0);
        value /= 10;
        if value == 0 {
            break;
        }
    }
    for &digit in &digits[at..] {
        out.push(char::from(digit));
    }
}

/// Appends `value` as a JSON string literal.
///
/// Besides what RFC 8259 requires, the line separators U+2028 and U+2029 and the next-line
/// character U+0085 are written as `\u` escapes: readers that split a stream into lines
/// (JSON Lines read with Python's `splitlines`, JavaScript before ES2019) treat them as line
/// ends and would cut a record in two.
pub fn escape_into(out: &mut String, value: &str) {
    out.push('"');
    // Characters that need no escape are copied in runs; only quotes, backslashes, control
    // characters and the three line separators end a run.
    let bytes = value.as_bytes();
    let mut run = 0;
    let mut from = 0;
    while let Some(i) = next_special(bytes, from) {
        let (escape, len) = match bytes[i] {
            b'"' => ("\\\"", 1),
            b'\\' => ("\\\\", 1),
            b'\n' => ("\\n", 1),
            b'\r' => ("\\r", 1),
            b'\t' => ("\\t", 1),
            0xE2 => match bytes.get(i + 1..i + 3) {
                Some([0x80, 0xA8]) => ("\\u2028", 3),
                Some([0x80, 0xA9]) => ("\\u2029", 3),
                _ => ("", 0),
            },
            0xC2 => match bytes.get(i + 1) {
                Some(0x85) => ("\\u0085", 2),
                _ => ("", 0),
            },
            _ => ("", 1),
        };
        if len == 0 {
            // A lead byte of some other character: part of the run.
            from = i + 1;
            continue;
        }
        out.push_str(&value[run..i]);
        if escape.is_empty() {
            let _ = write!(out, "\\u{:04x}", bytes[i]);
        } else {
            out.push_str(escape);
        }
        run = i + len;
        from = run;
    }
    out.push_str(&value[run..]);
    out.push('"');
}

/// The position of the first byte at or after `from` that may start something a JSON
/// string escapes: a quote, a backslash, a control character, or the lead byte 0xE2 or 0xC2
/// of a line separator (the caller checks the bytes after it). Eight bytes are tested at a
/// time, as one word, so that the long runs of plain text in messages and paths cost a few
/// operations per word rather than a comparison per byte; only a word that holds such a
/// byte is searched byte by byte.
fn next_special(bytes: &[u8], from: usize) -> Option<usize> {
    const ONES: u64 = 0x0101_0101_0101_0101;
    const HIGH: u64 = 0x8080_8080_8080_8080;
    // Nonzero exactly when some byte of `word` is below `n` (for n <= 0x80); bytes of 0x80
    // and above never count.
    let below = |word: u64, n: u64| word.wrapping_sub(ONES * n) & !word & HIGH;
    let equal = |word: u64, b: u8| below(word ^ (ONES * u64::from(b)), 1);
    let mut at = from;
    while let Some(chunk) = bytes.get(at..at + 8) {
        let word = u64::from_le_bytes(chunk.try_into().unwrap_or([0; 8]));
        let special = below(word, 0x20)
            | equal(word, b'"')
            | equal(word, b'\\')
            | equal(word, 0xE2)
            | equal(word, 0xC2);
        if special != 0 {
            break;
        }
        at += 8;
    }
    bytes[at..]
        .iter()
        .position(|&b| b < 0x20 || b == b'"' || b == b'\\' || b == 0xE2 || b == 0xC2)
        .map(|i| at + i)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The escaped string as a loop over characters writes it.
    fn escaped(value: &str) -> String {
        let mut out = String::from('"');
        for c in value.chars() {
            match c {
                '"' => out.push_str("\\\""),
                '\\' => out.push_str("\\\\"),
                '\n' => out.push_str("\\n"),
                '\r' => out.push_str("\\r"),
                '\t' => out.push_str("\\t"),
                '\u{2028}' => out.push_str("\\u2028"),
                '\u{2029}' => out.push_str("\\u2029"),
                '\u{85}' => out.push_str("\\u0085"),
                c if u32::from(c) < 0x20 => {
                    let _ = write!(out, "\\u{:04x}", u32::from(c));
                }
                c => out.push(c),
            }
        }
        out.push('"');
        out
    }

    #[test]
    fn strings_are_escaped_as_byte_by_byte() {
        tx0_testkit::check("escape words", 2000, |g| {
            // Plain text with the bytes that need an escape, and multi-byte characters
            // around word boundaries.
            let value = g.string_of(0..=40, "ab\"\\\n\r\t\u{1}\u{1f}\u{7f} \u{e9}\u{20ac}\u{1f600}\u{2028}\u{2029}\u{85}\u{a0}\u{2027}\u{202a}\u{2000}");
            let mut out = String::new();
            escape_into(&mut out, &value);
            assert_eq!(out, escaped(&value), "{value:?}");
        });
    }
}
