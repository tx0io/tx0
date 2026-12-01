use tx0_config::{Level, RuleInfo, Tier};
use tx0_diagnostics::{Applicability, Edit, Span};
use tx0_go::kind::{IDENT, INTERFACE_TYPE, TYPE_SPEC};
use tx0_rule::{Context, Rule};

use super::info;

/// `func log(args ...interface{})`: since Go 1.18 the predeclared `any` names the empty
/// interface, and the standard library and most code write it so.
///
/// Reported is an empty interface type, `interface{}`, in a module whose `go.mod` names Go
/// 1.18 or later, in a file that does not declare `any` itself. The fix writes `any` and is
/// safe. Without a `go.mod`, the code may be for an older Go, and nothing is reported.
pub(crate) struct EmptyInterfaceSpelledOut(RuleInfo);

impl EmptyInterfaceSpelledOut {
    pub(crate) fn new() -> Self {
        Self(info(
            "empty-interface-spelled-out",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "the empty interface is written `interface{}` where `any` names it",
        ))
    }
}

impl Default for EmptyInterfaceSpelledOut {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for EmptyInterfaceSpelledOut {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn project_file(&self) -> Option<tx0_rule::ProjectFile> {
        Some(crate::version::GO_MOD)
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text_has("interface{}") || !crate::version::at_least(cx, 18) {
            return;
        }
        let declares_any =
            cx.nodes_of(TYPE_SPEC).any(|t| t.child_token(IDENT).is_some_and(|n| n.text() == b"any"));
        if declares_any {
            return;
        }
        for ty in cx.nodes_of(INTERFACE_TYPE) {
            if ty.children().next().is_some() || ty.text() != b"interface{}" {
                continue;
            }
            let range = ty.text_range();
            cx.report(ty, "`any` names the empty interface")
                .fix(
                    Applicability::Safe,
                    "write `any`",
                    vec![Edit { span: Span::new(range.start, range.end), replacement: "any".to_owned() }],
                )
                .emit();
        }
    }
}
