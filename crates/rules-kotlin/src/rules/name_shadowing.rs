use tx0_config::{Level, RuleInfo, Tier};
use tx0_kotlin::kind::*;
use tx0_rule::{Context, Rule};

use super::info;
use crate::scope::{Scopes, VarKind};

/// `val value = value.trim()` inside a function with a parameter `value` hides the parameter
/// for the rest of the block. Reading the code later, it is easy to take one for the other.
/// The Kotlin compiler warns about it as well.
pub(crate) struct NameShadowing(RuleInfo);

impl NameShadowing {
    pub(crate) fn new() -> Self {
        Self(info(
            "local-shadows-outer-name",
            Tier::Strict,
            Level::Warning,
            &["smell"],
            "a local variable or lambda parameter has the name of a parameter or local variable of the enclosing function",
        ))
    }
}

impl Default for NameShadowing {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for NameShadowing {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        let mut by_name: std::collections::BTreeMap<&str, Vec<&crate::scope::Var>> =
            std::collections::BTreeMap::new();
        for var in scopes.vars() {
            if matches!(
                var.kind,
                VarKind::Local
                    | VarKind::Param
                    | VarKind::LambdaParam
                    | VarKind::LoopVar
                    | VarKind::CatchParam
            ) {
                by_name.entry(var.name.as_str()).or_default().push(var);
            }
        }
        for vars in by_name.values() {
            if vars.len() < 2 {
                continue;
            }
            for var in vars {
                if !matches!(var.kind, VarKind::Local | VarKind::LambdaParam) {
                    continue;
                }
                let decl = scopes.node(var.decl);
                let shadowed = vars.iter().any(|other| {
                    let outer = scopes.node(other.decl);
                    other.decl != var.decl
                        && outer.text_range().start < decl.text_range().start
                        && visible_at(outer, decl)
                });
                if !shadowed {
                    continue;
                }
                let at = decl.child(NAME).unwrap_or(decl);
                cx.report(at, format!("`{}` hides a variable of the same name declared before it", var.name))
                    .note("give it a name of its own")
                    .emit();
            }
        }
    }
}

/// Whether the variable declared by `outer` is still in scope at `inner`: the scope that
/// declares it contains `inner`, and no function or class lies between them.
fn visible_at(outer: tx0_syntax::SyntaxNode<'_>, inner: tx0_syntax::SyntaxNode<'_>) -> bool {
    let scope = match outer.kind() {
        PARAM => outer.ancestors().find(|a| {
            matches!(
                a.kind(),
                FUN_DECL | LAMBDA_EXPR | ANON_FUN | FOR_STMT | CATCH_CLAUSE | SECONDARY_CONSTRUCTOR
            )
        }),
        _ => outer.ancestors().find(|a| {
            matches!(
                a.kind(),
                BLOCK
                    | LAMBDA_EXPR
                    | WHEN_EXPR
                    | FOR_STMT
                    | PROPERTY_ACCESSOR
                    | FUN_DECL
                    | CLASS_BODY
                    | SOURCE_FILE
            )
        }),
    };
    let Some(scope) = scope.filter(|s| !matches!(s.kind(), CLASS_BODY | SOURCE_FILE)) else { return false };
    let range = scope.text_range();
    if !(range.start <= inner.text_range().start && inner.text_range().end <= range.end) {
        return false;
    }
    !inner
        .ancestors()
        .take_while(|a| a.id() != scope.id())
        .any(|a| matches!(a.kind(), FUN_DECL | CLASS_BODY | OBJECT_LITERAL | ANON_FUN))
}
