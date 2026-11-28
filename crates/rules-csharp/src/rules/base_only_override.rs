use tx0_config::{Level, RuleInfo, Tier};
use tx0_csharp::kind::{
    BASE_EXPR, BLOCK, EXPR_STMT, METHOD_DECL, NAME, OVERRIDE_KW, PARAM, PARAM_LIST, RETURN_STMT, SEALED_KW,
};
use tx0_rule::{Context, Rule};

use crate::syntax::{Call, attributes, body, has_modifier, name, name_text, unparen};

use super::info;

/// An override whose whole body is `base.M(a, b)` behaves exactly like not overriding at all,
/// and adds a member that readers have to check. Overrides with attributes, or that change
/// the accessibility or seal the method, are left alone.
pub(crate) struct BaseOnlyOverride(RuleInfo);

impl BaseOnlyOverride {
    pub(crate) fn new() -> Self {
        Self(info(
            "base-only-override",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "an override only calls the base method with the same arguments",
        ))
    }
}

impl Default for BaseOnlyOverride {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for BaseOnlyOverride {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for decl in cx.nodes_of(METHOD_DECL) {
            if !has_modifier(decl, OVERRIDE_KW)
                || has_modifier(decl, SEALED_KW)
                || !attributes(decl).is_empty()
            {
                continue;
            }
            let Some(code) = body(decl) else { continue };
            let expr = if code.kind() == BLOCK {
                let mut stmts = code.children();
                let (Some(only), None) = (stmts.next(), stmts.next()) else { continue };
                if only.kind() != EXPR_STMT && only.kind() != RETURN_STMT {
                    continue;
                }
                let Some(e) = only.first_child() else { continue };
                e
            } else {
                code
            };
            let Some(call) = Call::of(unparen(expr)) else { continue };
            if call.receiver.is_none_or(|r| r.kind() != BASE_EXPR) || Some(call.name.text()) != name(decl) {
                continue;
            }
            let params: Vec<&[u8]> = decl
                .child(PARAM_LIST)
                .into_iter()
                .flat_map(tx0_syntax::SyntaxNode::children)
                .filter(|p| p.kind() == PARAM)
                .filter_map(|p| p.child(NAME).map(tx0_syntax::SyntaxNode::text))
                .collect();
            let args: Vec<&[u8]> = call.arguments().map(tx0_syntax::SyntaxNode::text).collect();
            if params == args {
                let shown = name_text(decl);
                cx.report(decl.child(NAME).unwrap_or(decl), format!("`{shown}` only calls the base method"))
                    .emit();
            }
        }
    }
}
