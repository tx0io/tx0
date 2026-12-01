use tx0_config::{Level, RuleInfo, Tier};
use tx0_diagnostics::Applicability;
use tx0_diagnostics::Edit;
use tx0_diagnostics::Span;
use tx0_kotlin::kind::*;
use tx0_rule::{Context, Rule};

use super::info;
use crate::scope::Scopes;
use crate::scope::VarKind;
use crate::syntax::*;

/// A `var` that keeps its initial value is a `val` that tells readers to look for changes that
/// never come. Declaring it `val` documents that it does not change, and the compiler then
/// enforces it.
pub(crate) struct VarCouldBeVal(RuleInfo);

impl VarCouldBeVal {
    pub(crate) fn new() -> Self {
        Self(info(
            "var-could-be-val",
            Tier::Recommended,
            Level::Warning,
            &["smell"],
            "a local `var` is never assigned after its declaration",
        ))
    }
}

impl Default for VarCouldBeVal {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for VarCouldBeVal {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        for var in scopes.vars() {
            if var.kind != VarKind::Local || !var.mutable || !var.writes.is_empty() {
                continue;
            }
            let decl = scopes.node(var.decl);
            if decl.kind() != PROPERTY_DECL
                || initializer(decl).is_none() && decl.child(PROPERTY_DELEGATE).is_none()
            {
                continue;
            }
            let Some(keyword) = decl.child_token(VAR_KW) else { continue };
            let range = keyword.text_range();
            cx.report(
                decl.child(NAME).unwrap_or(decl),
                format!("`{}` is never assigned again and can be a `val`", var.name),
            )
            // not safe: an assignment under an annotation (`@Suppress(..) x = 2`) is not seen
            // as a write yet, and `val` would then not compile
            .fix(
                Applicability::Unsafe,
                "declare it with `val`",
                vec![Edit { span: Span::new(range.start, range.end), replacement: "val".to_owned() }],
            )
            .emit();
        }
    }
}
