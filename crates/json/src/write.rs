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
pub fn escape_into(out: &mut String, value: &str) {
    out.push('"');
    // Characters that need no escape are copied in runs; only quotes, backslashes and
    // control characters, which are ASCII, end a run.
    let bytes = value.as_bytes();
    let mut run = 0;
    for (i, &b) in bytes.iter().enumerate() {
        let escape = match b {
            b'"' => "\\\"",
            b'\\' => "\\\\",
            b'\n' => "\\n",
            b'\r' => "\\r",
            b'\t' => "\\t",
            0..0x20 => "",
            _ => continue,
        };
        out.push_str(&value[run..i]);
        if escape.is_empty() {
            let _ = write!(out, "\\u{b:04x}");
        } else {
            out.push_str(escape);
        }
        run = i + 1;
    }
    out.push_str(&value[run..]);
    out.push('"');
}
