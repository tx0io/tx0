use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};

use super::{as_written, info, library_function};
use crate::facts::{Calls, array_length, char_array};
use crate::scope::{DeclKind, Scopes};
use crate::syntax::literal_string;

/// `sprintf(buf, "%s: %s", user, msg)` writes as much as the arguments make, however large
/// `buf` is. `snprintf` with the size of the buffer cannot run past it.
///
/// A call is left alone when the buffer is an array the file declares with a literal
/// length, the format a string literal, and the longest text the format can make fits:
/// numbers and characters only, whose widths are bounded.
pub(crate) struct UnboundedSprintf(RuleInfo);

impl UnboundedSprintf {
    pub(crate) fn new() -> Self {
        Self(info(
            "unbounded-sprintf",
            Tier::Strict,
            Level::Warning,
            &["security", "cwe-120"],
            "`sprintf` writes formatted text into a buffer whose size it does not know",
        ))
    }
}

impl Default for UnboundedSprintf {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for UnboundedSprintf {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[tx0_c::kind::CALL_EXPR]).tokens(&["sprintf", "vsprintf"])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        for call in Calls::named(cx, &[b"sprintf", b"vsprintf"]) {
            if !library_function(&scopes, call.name()) {
                continue;
            }
            let Some(args) = call.arguments() else { continue };
            let (Some(destination), Some(format)) = (args.first(), args.get(1)) else { continue };
            let capacity = scopes
                .decl_of(*destination)
                .filter(|d| d.kind != DeclKind::Parameter && char_array(d))
                .and_then(|d| array_length(&d));
            let longest = literal_string(*format).and_then(|f| longest_output(&f));
            if let (Some(capacity), Some(longest)) = (capacity, longest)
                && longest < capacity
            {
                continue;
            }
            if !as_written(&scopes, call.node) {
                continue;
            }
            let name = String::from_utf8_lossy(call.name()).into_owned();
            cx.report(call.callee, format!("`{name}` does not know how large its buffer is"))
                .note("use `snprintf` with the size of the buffer")
                .emit();
        }
    }
}

/// The longest text a format can produce, if every conversion has a bounded width.
fn longest_output(format: &[u8]) -> Option<u64> {
    let mut total: u64 = 0;
    let mut i = 0;
    while i < format.len() {
        if format[i] != b'%' {
            total += 1;
            i += if format[i] == b'\\' { 2 } else { 1 };
            continue;
        }
        i += 1;
        while format.get(i).is_some_and(|c| b"-+ #0".contains(c)) {
            i += 1;
        }
        let mut width: u64 = 0;
        while let Some(d) = format.get(i).filter(|c| c.is_ascii_digit()) {
            width = width * 10 + u64::from(d - b'0');
            i += 1;
        }
        if format.get(i) == Some(&b'*') || format.get(i) == Some(&b'.') {
            return None;
        }
        let mut long = false;
        while let Some(&c) = format.get(i).filter(|c| b"hlLjzt".contains(c)) {
            long |= c != b'h';
            i += 1;
        }
        let natural: u64 = match *format.get(i)? {
            b'%' | b'c' => 1,
            b'd' | b'i' => {
                if long {
                    20
                } else {
                    11
                }
            }
            b'u' => {
                if long {
                    20
                } else {
                    10
                }
            }
            b'x' | b'X' => {
                if long {
                    16
                } else {
                    8
                }
            }
            b'o' => {
                if long {
                    22
                } else {
                    11
                }
            }
            b'p' => 18,
            _ => return None,
        };
        total += natural.max(width);
        i += 1;
    }
    Some(total)
}
