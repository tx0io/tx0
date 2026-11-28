use tx0_config::{Level, RuleInfo, Tier};
use tx0_go::kind::CALL_EXPR;
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::scope::{self, Scopes};
use crate::syntax::{arguments, called, method_call};

/// `t.Format("YYYY-MM-DD")`: Go writes layouts with a reference time, `Mon Jan 2 15:04:05
/// MST 2006`, so `2006-01-02` is a date. Placeholders from other languages, such as
/// `YYYY`, `dd`, `HH` or `mm`, are not special: `Format` prints them as they are and
/// `Parse` expects to find them in the input. Within a layout, `01` after an hour is a
/// month, not the minutes, which are `04`.
///
/// The layout must be a constant string of the file, passed to `time.Parse`,
/// `time.ParseInLocation`, or to a method `Format` or `AppendFormat` in a file that imports
/// `time`. It is reported when it contains a run of letters `YYYY`, `yyyy`, `YY`, `yy`,
/// `DD`, `dd`, `HH`, `hh`, `mm`, `ss` or `SS`, or `01` right after `15:` or `03:`.
pub(crate) struct ForeignTimeLayout(RuleInfo);

impl ForeignTimeLayout {
    pub(crate) fn new() -> Self {
        Self(info(
            "foreign-time-layout",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "a time layout is written with placeholders such as `YYYY` that Go's `time` package takes literally",
        ))
    }
}

impl Default for ForeignTimeLayout {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ForeignTimeLayout {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[CALL_EXPR]).imports(&["time"])
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !scope::imports(cx.tree(), b"time") {
            return;
        }
        let scopes = Scopes::of(cx);
        for call in cx.nodes_of(CALL_EXPR) {
            let Some(layout) = layout_argument(&scopes, call) else { continue };
            let Some(text) = scopes.constant_string(layout) else { continue };
            let text = String::from_utf8_lossy(&text).into_owned();
            if let Some(token) = foreign_token(&text) {
                cx.report(layout, format!("`{token}` in the layout `{text}` is not a placeholder of `time`"))
                    .note("layouts show the reference time Mon Jan 2 15:04:05 MST 2006, as in \"2006-01-02 15:04\"")
                    .emit();
            } else if minutes_as_month(&text) {
                cx.report(layout, format!("`01` after the hour in the layout `{text}` is the month"))
                    .note("the minutes of the reference time are `04`")
                    .emit();
            }
        }
    }
}

/// The layout argument of a call that formats or parses a time.
fn layout_argument<'a>(scopes: &Scopes<'_>, call: SyntaxNode<'a>) -> Option<SyntaxNode<'a>> {
    let args = arguments(call);
    match called(scopes, call) {
        Some((b"time", b"Parse" | b"ParseInLocation")) => return args.first().copied(),
        Some(_) => return None,
        None => {}
    }
    match (method_call(call)?.1, args.as_slice()) {
        (b"Format", [layout]) | (b"AppendFormat", [_, layout]) => Some(*layout),
        _ => None,
    }
}

/// Placeholders of other date formats that Go's layouts do not know.
const FOREIGN: [&str; 11] = ["DD", "HH", "SS", "YY", "YYYY", "dd", "hh", "mm", "ss", "yy", "yyyy"];

/// The first run of letters in a layout that is a placeholder of another format.
fn foreign_token(layout: &str) -> Option<&str> {
    layout
        .split(|c: char| !c.is_ascii_alphabetic())
        .find(|run| FOREIGN.contains(run) || run.starts_with("YYYY") || run.starts_with("yyyy"))
}

/// Whether the layout has `01`, the month, where the minutes of an hour belong.
fn minutes_as_month(layout: &str) -> bool {
    layout.contains("15:01") || layout.contains("03:01")
}
