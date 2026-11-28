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
        self.out.push_str(&value.to_string());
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
        self.out.push_str(&value.to_string());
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
    for c in value.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if u32::from(c) < 0x20 => {
                let _ = write!(out, "\\u{:04x}", u32::from(c));
            }
            c => out.push(c),
        }
    }
    out.push('"');
}
