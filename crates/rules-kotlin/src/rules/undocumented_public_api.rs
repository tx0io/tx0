use tx0_config::{Level, RuleInfo, Tier};
use tx0_kotlin::kind::*;
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::*;

/// A public declaration is used by code that does not see its body. A documentation comment says what
/// it is for. Overrides, private and internal declarations and members of private classes
/// are left out.
pub(crate) struct UndocumentedPublicApi(RuleInfo);

impl UndocumentedPublicApi {
    pub(crate) fn new() -> Self {
        Self(info(
            "undocumented-public-declaration",
            Tier::Strict,
            Level::Warning,
            &["maintainability"],
            "a public class or function at the top level or in a public class has no documentation comment",
        ))
    }
}

impl Default for UndocumentedPublicApi {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for UndocumentedPublicApi {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for decl in cx.nodes_of(CLASS_DECL).chain(cx.nodes_of(FUN_DECL)).chain(cx.nodes_of(OBJECT_DECL)) {
            if decl.kind() == FUN_DECL && is_local(decl) || decl.child(NAME).is_none() {
                continue;
            }
            let hidden = |d: tx0_syntax::SyntaxNode<'_>| {
                has_modifier(d, PRIVATE_KW) || has_modifier(d, INTERNAL_KW) || has_modifier(d, PROTECTED_KW)
            };
            if hidden(decl)
                || has_modifier(decl, OVERRIDE_KW)
                || decl.ancestors().any(|a| {
                    matches!(a.kind(), CLASS_DECL | OBJECT_DECL) && hidden(a)
                        || matches!(a.kind(), FUN_DECL | LAMBDA_EXPR | OBJECT_LITERAL)
                })
            {
                continue;
            }
            let documented =
                decl.first_token().is_some_and(|t| t.leading_trivia().any(|p| p.kind() == DOC_COMMENT));
            if documented {
                continue;
            }
            let Some(name) = decl.child(NAME) else { continue };
            cx.report(name, format!("the public `{}` has no documentation comment", text(name))).emit();
        }
    }
}
