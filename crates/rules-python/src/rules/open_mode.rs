use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use crate::api::{Args, Keyword, calls_named, keyword_constant};
use crate::syntax::{string_value, unparen};

/// `open(path, "rw")`, `open(path, "rb", encoding="utf-8")`: `open` accepts a mode made
/// of one of `r`, `w`, `x` and `a`, optionally `+`, and at most one of `b` and `t`, each
/// once. Any other mode raises `ValueError`, and so does an encoding, `errors` or
/// `newline` other than `None` given with a binary mode.
///
/// Only modes written as string literals are checked, for the builtin `open`, `io.open`
/// and `os.fdopen`.
pub(crate) struct OpenMode(RuleInfo);

impl OpenMode {
    pub(crate) fn new() -> Self {
        Self(info(
            "open-mode",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "a file is opened with a mode or arguments that `open` refuses",
        ))
    }
}

impl Default for OpenMode {
    fn default() -> Self {
        Self::new()
    }
}

/// What is wrong with a mode, if anything.
pub(crate) fn mode_problem(mode: &str) -> Option<String> {
    let mut seen = String::new();
    for c in mode.chars() {
        if !"rwxabt+U".contains(c) {
            return Some(format!("`{c}` is not a mode character"));
        }
        if seen.contains(c) {
            return Some(format!("`{c}` is given twice"));
        }
        seen.push(c);
    }
    let main = seen.chars().filter(|c| "rwxa".contains(*c)).count();
    if seen.contains('U') {
        return Some("the mode `U` was removed in Python 3.11".to_owned());
    }
    if main != 1 {
        return Some("it needs exactly one of `r`, `w`, `x` and `a`".to_owned());
    }
    if seen.contains('b') && seen.contains('t') {
        return Some("it cannot be both binary and text".to_owned());
    }
    None
}

impl Rule for OpenMode {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut scopes = None;
        for (call, name) in calls_named(cx, &mut scopes, &["open", "io.open", "os.fdopen"]) {
            let Some(args) = Args::of(call) else { continue };
            let Some(node) = args.get(1, "mode").map(unparen) else { continue };
            let Some(value) = string_value(node).filter(|v| !v.bytes) else { continue };
            let Ok(mode) = String::from_utf8(value.value) else { continue };
            if let Some(problem) = mode_problem(&mode) {
                cx.report(node, format!("`{name}` refuses the mode `{mode}`: {problem}")).emit();
                continue;
            }
            if mode.contains('b')
                && let Some(text_only) = ["encoding", "errors", "newline"]
                    .into_iter()
                    .find(|k| args.keyword(k).is_some_and(|v| keyword_constant(v) != Some(Keyword::None)))
            {
                cx.report(node, format!("`{name}` refuses `{text_only}` with the binary mode `{mode}`"))
                    .emit();
            }
        }
    }
}
