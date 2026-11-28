use tx0_config::{Level, RuleInfo, Tier};
use tx0_go::kind::{CALL_EXPR, FUNC_DECL, IDENT};
use tx0_rule::{Context, Rule};

use super::info;
use crate::scope::{self, Scopes};
use crate::syntax::{arguments, called};

/// `func valid(s string) bool { return regexp.MustCompile("^[a-z]+$").MatchString(s) }`:
/// the pattern is compiled again on every call, which costs far more than matching it.
/// A package-level variable compiles it once, when the program starts.
///
/// Reported are calls of `regexp.MustCompile` and `regexp.Compile` with a constant pattern
/// inside a function other than `init` and `main`. Loops are the subject of
/// `regexp-in-loop`.
pub(crate) struct RegexpCompiledPerCall(RuleInfo);

impl RegexpCompiledPerCall {
    pub(crate) fn new() -> Self {
        Self(info(
            "regexp-compiled-per-call",
            Tier::Strict,
            Level::Warning,
            &["performance"],
            "a constant regular expression is compiled each time a function runs",
        ))
    }
}

impl Default for RegexpCompiledPerCall {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for RegexpCompiledPerCall {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !scope::imports(cx.tree(), b"regexp") || cx.path().ends_with("_test.go") {
            return;
        }
        let scopes = Scopes::of(cx);
        for call in cx.nodes_of(CALL_EXPR) {
            if !matches!(called(&scopes, call), Some((b"regexp", b"MustCompile" | b"Compile"))) {
                continue;
            }
            let Some(function) = call.ancestors().find(|a| a.kind() == FUNC_DECL) else { continue };
            let name = function.child_token(IDENT).map(tx0_syntax::SyntaxToken::text);
            if matches!(name, Some(b"init" | b"main")) {
                continue;
            }
            let constant = arguments(call).first().is_some_and(|p| scopes.constant_string(*p).is_some());
            let in_loop =
                call.ancestors().take_while(|a| *a != function).any(|a| a.kind() == tx0_go::kind::FOR_STMT);
            if constant && !in_loop {
                cx.report(call, "the pattern is compiled again on every call")
                    .note("compile it once into a package-level variable")
                    .emit();
            }
        }
    }
}
