use tx0_cpp::kind::{CHAR_KW, DECLARATION, FOR_STMT, GT, GT_EQ, INIT_DECLARATOR, LT, LT_EQ, NEQ, SHORT_KW};

use crate::cxx::MemberCall;
use crate::facts::name_of;
use crate::scope::Scopes;
use crate::syntax::{operation, unparen};
use crate::types::{Base, decl_type};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;

/// When the bound can exceed the range of the counter, as an `int` or a `size()` can for a
/// `short`, the counter overflows and wraps, and the loop never ends or skips elements. The
/// counter needs at least the type of its bound.
pub(crate) struct LoopVariableTooSmall(RuleInfo);

impl LoopVariableTooSmall {
    pub(crate) fn new() -> Self {
        Self(info(
            "loop-variable-too-small",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "a loop counter of type `char` or `short` is compared with a wider bound, so it may wrap around before reaching it",
        ))
    }
}

impl Default for LoopVariableTooSmall {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for LoopVariableTooSmall {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        for statement in cx.nodes_of(FOR_STMT) {
            let Some(declaration) = statement.child(DECLARATION) else { continue };
            let Some(specifiers) = declaration.child(tx0_cpp::kind::SPECIFIERS) else { continue };
            let small = specifiers.child_tokens().any(|t| t.kind() == CHAR_KW || t.kind() == SHORT_KW);
            if !small {
                continue;
            }
            let Some(init) = declaration.child(INIT_DECLARATOR) else { continue };
            let Some(name) = init.first_child().and_then(crate::syntax::declarator_name) else { continue };
            let Some(condition) = statement.children().find(|c| c.kind() == tx0_cpp::kind::BINARY_EXPR)
            else {
                continue;
            };
            let Some(op) = operation(condition).filter(|o| [LT, LT_EQ, GT, GT_EQ, NEQ].contains(&o.op()))
            else {
                continue;
            };
            let counter_left = unparen(op.left).text() == name.text();
            let bound = if counter_left { op.right } else { op.left };
            let wide = MemberCall::of(unparen(bound)).is_some_and(|c| matches!(c.name, b"size" | b"length"))
                || scopes.decl_of(bound).is_some_and(|d| {
                    let words = d.specifiers.is_some_and(|s| s.child_tokens().any(|t| matches!(t.kind(), k if k == tx0_cpp::kind::INT_KW || k == tx0_cpp::kind::LONG_KW)))
                        && !d.specifiers.is_some_and(|s| s.child_tokens().any(|t| t.kind() == SHORT_KW || t.kind() == CHAR_KW));
                    let sized = d.specifiers.and_then(|s| s.child(tx0_cpp::kind::TYPEDEF_NAME)).is_some_and(|t| matches!(t.text(), b"size_t" | b"std::size_t" | b"int64_t" | b"uint64_t" | b"int32_t" | b"uint32_t"));
                    (words || sized) && decl_type(&scopes, &d).is_some_and(|t| t.derived.is_empty() && matches!(t.base, Base::Signed | Base::Unsigned))
                });
            if !wide || (!counter_left && unparen(op.right).text() != name.text()) {
                continue;
            }
            cx.report(
                condition,
                format!("the counter `{}` is narrower than the bound it is compared with", name_of(name)),
            )
            .note("declare the counter with the type of the bound")
            .emit();
        }
    }
}
