use tx0_config::{Level, RuleInfo, Tier};
use tx0_kotlin::kind::*;
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::*;

/// `String.format("%s: %d", name)` throws `MissingFormatArgumentException` at run time, and
/// extra arguments are silently ignored. Reported for `String.format(...)` and
/// `"...".format(...)` when the format is a literal without explicit argument indices and no
/// argument is spread.
pub(crate) struct FormatArguments(RuleInfo);

impl FormatArguments {
    pub(crate) fn new() -> Self {
        Self(info(
            "format-argument-count",
            Tier::Default,
            Level::Error,
            &["bug"],
            "a format string asks for more or fewer arguments than are passed",
        ))
    }
}

impl Default for FormatArguments {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for FormatArguments {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for node in cx.nodes_of(CALL_EXPR) {
            let Some(call) = Call::of(node) else { continue };
            if call.name() != Some("format") {
                continue;
            }
            let Some(receiver) = call.receiver().map(unparen) else { continue };
            let mut args = call.args();
            let format = if receiver.kind() == STRING_TEMPLATE {
                // `"...".format(locale, ...)` takes a locale first.
                if args.first().is_some_and(|a| text(*a).contains("Locale")) {
                    args.remove(0);
                }
                receiver
            } else if names(receiver, "String") && !args.is_empty() {
                let first = args.remove(0);
                // A locale may come first.
                if unparen(first).kind() == STRING_TEMPLATE {
                    first
                } else if !args.is_empty() {
                    args.remove(0)
                } else {
                    continue;
                }
            } else {
                continue;
            };
            let Some(pattern) = string_value(unparen(format)) else { continue };
            let spread =
                node.child(ARG_LIST).is_some_and(|l| l.children().any(|a| a.child_token(STAR).is_some()));
            let Some(wanted) = specifiers(pattern) else { continue };
            if spread || wanted == args.len() {
                continue;
            }
            let message = if wanted > args.len() {
                format!(
                    "the format asks for {wanted} arguments but {} are passed; it throws at run time",
                    args.len()
                )
            } else {
                format!(
                    "the format uses {wanted} arguments but {} are passed; the rest are ignored",
                    args.len()
                )
            };
            cx.report(node, message).emit();
        }
    }
}

/// The number of arguments a format string consumes, or `None` if it uses explicit indices
/// or relative references, or is malformed.
fn specifiers(pattern: &str) -> Option<usize> {
    let bytes = pattern.as_bytes();
    let mut count = 0;
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] != b'%' {
            i += 1;
            continue;
        }
        i += 1;
        let start = i;
        while i < bytes.len() && (bytes[i].is_ascii_digit() || b"-#+ 0,(.".contains(&bytes[i])) {
            i += 1;
        }
        let conversion = *bytes.get(i)?;
        match conversion {
            b'%' | b'n' if i == start => {}
            b'$' | b'<' => return None,
            b't' | b'T' => {
                i += 1;
                count += 1;
            }
            c if c.is_ascii_alphabetic() => count += 1,
            _ => return None,
        }
        i += 1;
    }
    Some(count)
}
