use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::CALL_EXPR;
use tx0_rule::{Context, Rule};

use crate::api::{Args, callee_last};
use crate::syntax::{string_value, unparen};

use super::info;

/// `%I` gives hours from 1 to 12 and needs `%p` to tell morning from afternoon; `%H` already
/// gives 0 to 23, so an AM/PM marker beside it repeats or contradicts it. Checked are literal
/// formats given to `strftime` and `strptime`.
pub(crate) struct StrftimeHourMarkerMismatch(RuleInfo);

impl StrftimeHourMarkerMismatch {
    pub(crate) fn new() -> Self {
        Self(info(
            "strftime-hour-marker-mismatch",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "a date format uses the 12-hour `%I` without `%p`, or the 24-hour `%H` with `%p`, so the time reads wrong",
        ))
    }
}

impl Default for StrftimeHourMarkerMismatch {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for StrftimeHourMarkerMismatch {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("%I") && !cx.text().contains("%p") {
            return;
        }
        for call in cx.nodes_of(CALL_EXPR) {
            let position = match callee_last(call) {
                Some(b"strftime") => 0,
                Some(b"strptime") => 1,
                _ => continue,
            };
            let Some(args) = Args::of(call) else { continue };
            let format = args
                .positional
                .get(position)
                .or_else(|| if position == 1 { args.positional.first() } else { None });
            let Some(literal) = format.map(|f| unparen(*f)) else { continue };
            let Some(value) = string_value(literal) else {
                let Some(other) = args.positional.first().map(|f| unparen(*f)).and_then(string_value) else {
                    continue;
                };
                check_format(cx, literal, &other.value);
                continue;
            };
            check_format(cx, literal, &value.value);
        }
    }
}

/// Reports a format with `%I` but no `%p`, or with `%H` and `%p`.
fn check_format(cx: &mut Context<'_>, literal: tx0_syntax::SyntaxNode<'_>, value: &[u8]) {
    let mut directives = Vec::new();
    let mut at = 0;
    while at + 1 < value.len() {
        if value[at] == b'%' {
            directives.push(value[at + 1]);
            at += 2;
        } else {
            at += 1;
        }
    }
    let twelve = directives.contains(&b'I');
    let marker = directives.contains(&b'p');
    let message = if twelve && !marker {
        "`%I` counts hours from 1 to 12, but no `%p` says which half of the day"
    } else if marker && directives.contains(&b'H') && !twelve {
        "`%H` already counts 24 hours, so `%p` beside it repeats or contradicts it"
    } else {
        return;
    };
    cx.report(literal, message).emit();
}
