use tx0_config::{Level, RuleInfo, Tier};
use tx0_diagnostics::{Applicability, Edit, Span};
use tx0_go::kind::{CALL_EXPR, LITERAL, NAME};
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use crate::scope::{self, Scopes};
use crate::syntax::{arguments, called, error_like, spreads, unparen};

/// `fmt.Errorf("open config: %v", err)`: the new error carries only the text of `err`, so
/// `errors.Is` and `errors.As` cannot reach the cause any more. `%w` prints the same text
/// and keeps the cause reachable.
///
/// The format must be a constant string of the file without a `%w` verb, and the argument
/// printed with `%v` or `%s` a variable whose name marks it as an error (`err`, or ending in
/// `err` or `Err`). Hiding the cause can be deliberate, at the boundary of a package whose
/// callers should not depend on it, so the rule is strict. When the format is a string
/// literal in the call itself, the fix writes `%w`; it is unsafe, since callers may start
/// to see the cause.
pub(crate) struct ErrorNotWrapped(RuleInfo);

impl ErrorNotWrapped {
    pub(crate) fn new() -> Self {
        Self(info(
            "error-not-wrapped",
            Tier::Strict,
            Level::Warning,
            &["maintainability"],
            "`fmt.Errorf` prints an error with `%v` or `%s`, so callers cannot unwrap it",
        ))
    }
}

impl Default for ErrorNotWrapped {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ErrorNotWrapped {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[CALL_EXPR]).imports(&["fmt"])
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !scope::imports(cx.tree(), b"fmt") {
            return;
        }
        let scopes = Scopes::of(cx);
        for call in cx.nodes_of(CALL_EXPR) {
            if called(&scopes, call) != Some((b"fmt", b"Errorf")) || spreads(call) {
                continue;
            }
            let args = arguments(call);
            let Some((format, values)) = args.split_first() else { continue };
            let Some(text) = scopes.constant_string(*format) else { continue };
            let Some(verbs) = verbs(&text) else { continue };
            if verbs.len() != values.len() || verbs.iter().any(|v| v.letter == b'w') {
                continue;
            }
            for (verb, value) in verbs.iter().zip(values) {
                let value = unparen(*value);
                if !matches!(verb.letter, b'v' | b's') || value.kind() != NAME || !error_like(value.text()) {
                    continue;
                }
                let name = String::from_utf8_lossy(value.text()).into_owned();
                let literal = unparen(*format);
                let raw = cx.text_of(literal);
                let mut report = cx
                    .report(value, format!("`{name}` is printed with `%{}`, so it cannot be unwrapped", char::from(verb.letter)))
                    .note("`%w` prints the same text and keeps the error reachable for `errors.Is` and `errors.As`");
                // Escapes would move the verb, so only literals without backslashes are fixed.
                if literal.kind() == LITERAL && !raw.contains('\\') && verb.flags_end == verb.start + 1 {
                    let at =
                        literal.text_range().start + 1 + u32::try_from(verb.start).unwrap_or(u32::MAX) + 1;
                    let edit = Edit { span: Span::new(at, at + 1), replacement: "w".to_owned() };
                    report = report.fix(Applicability::Unsafe, "wrap the error with `%w`", vec![edit]);
                }
                report.emit();
            }
        }
    }
}

/// A formatting verb: where its `%` is, where its flags end, and its letter.
struct Verb {
    start: usize,
    flags_end: usize,
    letter: u8,
}

/// The verbs of a format in order, or `None` if the format picks arguments by index or
/// takes a width or precision from the arguments.
fn verbs(format: &[u8]) -> Option<Vec<Verb>> {
    let mut out = Vec::new();
    let mut i = 0;
    while i < format.len() {
        if format[i] != b'%' {
            i += 1;
            continue;
        }
        let start = i;
        i += 1;
        while format.get(i).is_some_and(|b| b"#0+- .".contains(b) || b.is_ascii_digit()) {
            i += 1;
        }
        match format.get(i) {
            Some(b'%') => {}
            Some(b'[' | b'*') | None => return None,
            Some(&letter) => out.push(Verb { start, flags_end: i, letter }),
        }
        i += 1;
    }
    Some(out)
}
