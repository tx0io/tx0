use tx0_config::{Level, RuleInfo, Tier};
use tx0_kotlin::kind::*;
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::syntax::*;

/// `override fun equals(other: Any?) = this == other` calls `equals` again, and so does
/// `"$this"` in `toString`, until the stack overflows. Comparing the properties, or `===` for
/// identity, and building the string from the properties, ends.
pub(crate) struct SelfRecursiveMember(RuleInfo);

impl SelfRecursiveMember {
    pub(crate) fn new() -> Self {
        Self(info(
            "self-recursive-equals-or-tostring",
            Tier::Recommended,
            Level::Error,
            &["bug"],
            "`equals` uses `==` on `this`, or `toString` uses `this` in a string, and calls itself forever",
        ))
    }
}

impl Default for SelfRecursiveMember {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for SelfRecursiveMember {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for decl in cx.nodes_of(FUN_DECL) {
            if !has_modifier(decl, OVERRIDE_KW) {
                continue;
            }
            let Some(body) = function_body(decl) else { continue };
            let found = match name_of(decl) {
                Some("equals") => body.descendants().find(|n| {
                    n.kind() == BINARY_EXPR
                        && operator(*n).is_some_and(|op| matches!(op.kind(), EQ2 | NEQ))
                        && operands(*n).is_some_and(|(l, r)| plain_this(l) || plain_this(r))
                }),
                Some("toString") => body.descendants().find(|n| {
                    n.kind() == SHORT_TEMPLATE && n.first_child().is_some_and(plain_this)
                        || n.kind() == LONG_TEMPLATE && n.first_child().is_some_and(plain_this)
                        || Call::of(*n).is_some_and(|c| {
                            c.name() == Some("toString")
                                && c.arg_count() == 0
                                && c.receiver().is_none_or(plain_this)
                        })
                }),
                _ => None,
            };
            let Some(found) = found else { continue };
            if found
                .ancestors()
                .take_while(|a| a.id() != decl.id())
                .any(|a| matches!(a.kind(), LAMBDA_EXPR | OBJECT_LITERAL | ANON_FUN | FUN_DECL))
            {
                continue;
            }
            let name = name_of(decl).unwrap_or("equals");
            cx.report(found, format!("`{name}` calls itself here and never returns")).emit();
        }
    }
}

/// `this` without a label, the object whose member is being defined.
fn plain_this(node: SyntaxNode<'_>) -> bool {
    let node = unparen(node);
    node.kind() == THIS_EXPR && node.child_token(AT).is_none()
}
