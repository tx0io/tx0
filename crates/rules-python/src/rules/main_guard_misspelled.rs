use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::{BANG_EQ, COMPARE_EXPR, EQ_EQ, NAME};
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use crate::syntax::{string_value, unparen};

/// `if __name__ == "main":` never holds: a module run as a program is named `"__main__"`,
/// with two underscores on each side, so the block meant to run the program is skipped
/// and running the file does nothing.
///
/// Reported is `__name__` compared with `==` or `!=` to a string literal that is not
/// `"__main__"` but differs from it only in its underscores, such as `"main"`, `"_main_"`
/// or `"__main"`, or in one other character, such as `"__mian__"` read as a typo.
pub(crate) struct MainGuardMisspelled(RuleInfo);

impl MainGuardMisspelled {
    pub(crate) fn new() -> Self {
        Self(info(
            "main-guard-misspelled",
            Tier::Strict,
            Level::Warning,
            &["bug"],
            "`__name__` is compared with a misspelling of `\"__main__\"`, so the program's entry block never runs",
        ))
    }
}

impl Default for MainGuardMisspelled {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for MainGuardMisspelled {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[COMPARE_EXPR]).text(&["__name__"])
    }

    fn check(&self, cx: &mut Context<'_>) {
        for compare in cx.nodes_of(COMPARE_EXPR) {
            if !compare.child_tokens().any(|t| t.kind() == EQ_EQ || t.kind() == BANG_EQ) {
                continue;
            }
            let operands: Vec<_> = compare.children().map(unparen).collect();
            let [left, right] = operands.as_slice() else { continue };
            let is_name = |n: &tx0_syntax::SyntaxNode<'_>| n.kind() == NAME && n.text() == b"__name__";
            let literal = if is_name(left) {
                *right
            } else if is_name(right) {
                *left
            } else {
                continue;
            };
            let Some(value) = string_value(literal) else { continue };
            if value.bytes || !misspelled(&value.value) {
                continue;
            }
            let text = String::from_utf8_lossy(&value.value).into_owned();
            cx.report(literal, format!("a module run as a program is named `__main__`, never `{text}`"))
                .note("compare with `\"__main__\"`")
                .emit();
        }
    }
}

/// Whether a name reads as `__main__` written wrong.
fn misspelled(name: &[u8]) -> bool {
    const MAIN: &[u8] = b"__main__";
    if name == MAIN {
        return false;
    }
    let core: Vec<u8> = name.iter().copied().filter(|&c| c != b'_').collect();
    core == b"main"
        || (name.len() == MAIN.len() && name.iter().zip(MAIN).filter(|(a, b)| a != b).count() == 1)
        || transposed(name, MAIN)
}

/// Whether two names differ in two neighbouring characters swapped.
fn transposed(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let diff: Vec<usize> = (0..a.len()).filter(|&i| a[i] != b[i]).collect();
    matches!(diff.as_slice(), [i, j] if *j == i + 1 && a[*i] == b[*j] && a[*j] == b[*i])
}
