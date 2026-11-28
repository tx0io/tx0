use tx0_config::{Level, RuleInfo, Tier};
use tx0_go::kind::{CALL_EXPR, NAME, SELECTOR_EXPR};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::scope::{self, Scopes};
use crate::syntax::{arguments, called, enclosing_function, may_vary, same_tokens};

/// ```go
/// if _, err := os.Stat(path); os.IsNotExist(err) {
///     f, err := os.Create(path)
/// ```
/// Between the check and the creation another process can create the file, or put a
/// symbolic link there, and `os.Create` then truncates or writes through it. Opening with
/// `os.O_CREATE|os.O_EXCL` checks and creates in one step and fails if the file exists.
///
/// Reported is a call of `os.Create` or `os.WriteFile`, or of `os.OpenFile` whose flags do
/// not mention `O_EXCL`, on the same path expression, without calls, as an earlier call of
/// `os.Stat` or `os.Lstat` in the same function, when the function tests the error of the
/// check with `os.IsNotExist` or compares it with `fs.ErrNotExist` or `os.ErrNotExist`.
pub(crate) struct StatThenCreate(RuleInfo);

impl StatThenCreate {
    pub(crate) fn new() -> Self {
        Self(info(
            "stat-then-create",
            Tier::Recommended,
            Level::Warning,
            &["security", "cwe-367"],
            "a file is created after a separate check that it does not exist, leaving a gap for a race",
        ))
    }
}

impl Default for StatThenCreate {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for StatThenCreate {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[CALL_EXPR]).imports(&["os"])
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !scope::imports(cx.tree(), b"os") {
            return;
        }
        let scopes = Scopes::of(cx);
        let mut checks: Vec<SyntaxNode<'_>> = Vec::new();
        for call in cx.nodes_of(CALL_EXPR) {
            match called(&scopes, call) {
                Some((b"os", b"Stat" | b"Lstat")) => {
                    if let Some(path) = arguments(call).first().copied().filter(|p| !may_vary(*p)) {
                        checks.push(path);
                    }
                }
                Some((b"os", function @ (b"Create" | b"WriteFile" | b"OpenFile"))) => {
                    let args = arguments(call);
                    let Some(path) = args.first().copied() else { continue };
                    if function == b"OpenFile" && args.get(1).is_none_or(|flags| exclusive(*flags)) {
                        continue;
                    }
                    let function_node = enclosing_function(call);
                    let Some(check) = checks
                        .iter()
                        .copied()
                        .find(|c| enclosing_function(*c) == function_node && same_tokens(*c, path))
                    else {
                        continue;
                    };
                    if !function_node.is_some_and(|f| tests_missing(&scopes, f)) {
                        continue;
                    }
                    let shown = cx.text_of(path).to_owned();
                    let function = String::from_utf8_lossy(function);
                    cx.report(
                        call,
                        format!(
                            "`os.{function}` creates `{shown}` after a separate check that it is missing"
                        ),
                    )
                    .label(check, "checked here")
                    .note("open with `os.O_CREATE|os.O_EXCL`, which fails if the file exists")
                    .emit();
                }
                _ => {}
            }
        }
    }
}

/// Whether flags mention `O_EXCL`.
fn exclusive(flags: SyntaxNode<'_>) -> bool {
    std::iter::once(flags)
        .chain(flags.descendants())
        .any(|n| (n.kind() == SELECTOR_EXPR || n.kind() == NAME) && n.text().ends_with(b"O_EXCL"))
}

/// Whether a function tests an error for a missing file.
fn tests_missing(scopes: &Scopes<'_>, function: SyntaxNode<'_>) -> bool {
    function.descendants().any(|n| {
        matches!(called(scopes, n), Some((b"os", b"IsNotExist")))
            || (n.kind() == SELECTOR_EXPR
                && matches!(scopes.imported(n), Some((b"os" | b"io/fs", b"ErrNotExist"))))
    })
}
