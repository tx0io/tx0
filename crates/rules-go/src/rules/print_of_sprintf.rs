use tx0_config::{Level, RuleInfo, Tier};
use tx0_diagnostics::Applicability;
use tx0_go::kind::CALL_EXPR;
use tx0_rule::{Context, Rule, Triggers, replace};

use super::info;
use crate::scope::{self, Scopes};
use crate::syntax::{arguments, called, spreads};

/// `fmt.Println(fmt.Sprintf("%d items", n))`: formatting into a string only to print the
/// string makes an extra copy and hides the format from tools that check it against its
/// arguments. `fmt.Printf("%d items\n", n)` does both at once; the same holds for
/// `Fprint` and `Fprintf`.
///
/// Reported are calls of `Print` with the single argument `Sprintf(...)`, and of `Fprint`
/// with a writer and `Sprintf(...)`, all of `fmt`, resolved through the imports. The fix
/// calls `Printf` or `Fprintf` with the arguments of `Sprintf`, which prints the same, so
/// it is safe. `Println`, which adds a newline, is reported without a fix.
pub(crate) struct PrintOfSprintf(RuleInfo);

impl PrintOfSprintf {
    pub(crate) fn new() -> Self {
        Self(info(
            "print-of-sprintf",
            Tier::Strict,
            Level::Warning,
            &["style", "performance"],
            "a string formatted with `fmt.Sprintf` is printed right away instead of formatting while printing",
        ))
    }
}

impl Default for PrintOfSprintf {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for PrintOfSprintf {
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
            let Some((b"fmt", function @ (b"Print" | b"Println" | b"Fprint" | b"Fprintln"))) =
                called(&scopes, call)
            else {
                continue;
            };
            let args = arguments(call);
            let writer = function.starts_with(b"F");
            let inner = match (writer, args.as_slice()) {
                (false, [inner]) | (true, [_, inner]) => *inner,
                _ => continue,
            };
            if called(&scopes, inner) != Some((b"fmt", b"Sprintf")) || spreads(inner) {
                continue;
            }
            let name = String::from_utf8_lossy(function).into_owned();
            let formatted = if writer { "Fprintf" } else { "Printf" };
            let replacement = if function.ends_with(b"ln") {
                None
            } else {
                let inner_args = cx.text_of(inner.child(tx0_go::kind::ARG_LIST).unwrap_or(inner));
                let inner_args = inner_args.strip_prefix('(').and_then(|a| a.strip_suffix(')'));
                let callee = call.first_child().map_or("", |c| cx.text_of(c));
                let package = callee.rsplit_once('.').map_or("fmt", |(p, _)| p);
                inner_args.map(|inner_args| {
                    if writer {
                        format!("{package}.Fprintf({}, {inner_args})", cx.text_of(args[0]))
                    } else {
                        format!("{package}.Printf({inner_args})")
                    }
                })
            };
            let mut report = cx
                .report(call, format!("`fmt.{name}` prints a string that `fmt.Sprintf` just formatted"))
                .note(format!("call `fmt.{formatted}` with the format and its arguments"));
            if let Some(replacement) = replacement {
                report = report.fix(
                    Applicability::Safe,
                    format!("call `fmt.{formatted}`"),
                    vec![replace(call, replacement)],
                );
            }
            report.emit();
        }
    }
}
