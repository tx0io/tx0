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
        let _ = write!(self.out, "{value}");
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

/// Appends `value` as a JSON string literal.
pub fn escape_into(out: &mut String, value: &str) {
    out.push('"');
    // Runs of characters that need no escape are copied at once; the ones that do (quotes,
    // backslashes and control characters) are all ASCII, so a byte decides.
    let mut run = 0;
    for (i, &b) in value.as_bytes().iter().enumerate() {
        if b != b'"' && b != b'\\' && b >= 0x20 {
            continue;
        }
        out.push_str(&value[run..i]);
        match b {
            b'"' => out.push_str("\\\""),
            b'\\' => out.push_str("\\\\"),
            b'\n' => out.push_str("\\n"),
            b'\r' => out.push_str("\\r"),
            b'\t' => out.push_str("\\t"),
            b => {
                let _ = write!(out, "\\u{:04x}", u32::from(b));
            }
        }
        run = i + 1;
    }
    out.push_str(&value[run..]);
    out.push('"');
}
