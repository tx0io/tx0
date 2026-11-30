use tx0_config::{Level, RuleInfo, Tier};
use tx0_csharp::kind::{
    BASE_EXPR, BINARY_EXPR, CLASS_DECL, IDENT, INVOCATION_EXPR, MEMBER_ACCESS, METHOD_DECL, OVERRIDE_KW,
    PARAM, PARAM_LIST, PAREN_EXPR, PREFIX_EXPR,
};
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::syntax::{has_base_class, has_modifier, in_test_code, members, name, operation, text_has};

/// For a class that derives from `object` directly, `base.GetHashCode()` is the hash of the
/// object's identity and `base.Equals(other)` is reference equality. In a class that
/// overrides both to compare values, calling the base in one of them undoes the other: equal
/// values get different hash codes, so dictionaries and sets miss them, or `Equals` is false
/// for every pair of distinct objects, as in `return base.Equals(obj) && Id == other.Id;`.
///
/// Reported are, in a class without a base class that overrides both, `base.GetHashCode()`
/// when `Equals` does not call `base.Equals`, and `base.Equals` joined with `&&` to other
/// comparisons. An `Equals` that is reference equality agrees with any hash code. Tests are
/// left alone. Base lists whose entries all
/// look like interfaces (`I` and a capital letter) count as no base class.
pub(crate) struct ObjectIdentityInValueEquality(RuleInfo);

impl ObjectIdentityInValueEquality {
    pub(crate) fn new() -> Self {
        Self(info(
            "object-identity-in-value-equality",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "a class that compares values calls object's identity-based hash code or equality from its overrides",
        ))
    }
}

impl Default for ObjectIdentityInValueEquality {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ObjectIdentityInValueEquality {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !text_has(cx, &["base.GetHashCode", "base.Equals"]) {
            return;
        }
        for ty in cx.nodes_of(CLASS_DECL) {
            if has_base_class(ty) || in_test_code(cx, ty) {
                continue;
            }
            let overriding = |wanted: &[u8], params: usize| {
                members(ty).find(|m| {
                    m.kind() == METHOD_DECL
                        && has_modifier(*m, OVERRIDE_KW)
                        && name(*m) == Some(wanted)
                        && m.child(PARAM_LIST)
                            .map_or(0, |l| l.children().filter(|p| p.kind() == PARAM).count())
                            == params
                })
            };
            let (Some(equals), Some(hash)) = (overriding(b"Equals", 1), overriding(b"GetHashCode", 0)) else {
                continue;
            };
            for (method, called, other) in
                [(hash, "GetHashCode", "Equals"), (equals, "Equals", "GetHashCode")]
            {
                for call in base_calls(method, called) {
                    // An `Equals` that is reference equality itself agrees with any hash code;
                    // `base.Equals` is a mistake when it is combined with value comparisons.
                    let wrong = if called == "GetHashCode" {
                        base_calls(equals, "Equals").next().is_none()
                    } else {
                        conjoined(call)
                    };
                    if !wrong {
                        continue;
                    }
                    let message = if called == "GetHashCode" {
                        "`base.GetHashCode()` is the hash of the object's identity, but `Equals` compares values"
                    } else {
                        "`base.Equals` is reference equality here, so distinct objects are never equal"
                    };
                    cx.report(call, message)
                        .note(format!("the class derives from `object` and overrides `{other}` too; compute the result from the fields"))
                        .emit();
                }
            }
        }
    }
}

/// The calls `base.<name>(...)` in a method.
fn base_calls<'a>(method: SyntaxNode<'a>, called: &'a str) -> impl Iterator<Item = SyntaxNode<'a>> + 'a {
    method.descendants().filter(move |n| {
        n.kind() == INVOCATION_EXPR
            && n.first_child().is_some_and(|c| {
                c.kind() == MEMBER_ACCESS
                    && c.first_child().is_some_and(|b| b.kind() == BASE_EXPR)
                    && c.child_tokens()
                        .filter(|t| t.kind() == IDENT)
                        .last()
                        .is_some_and(|t| t.text() == called.as_bytes())
            })
    })
}

/// Whether a call is an operand of `&&`, possibly in parentheses or negated.
fn conjoined(call: SyntaxNode<'_>) -> bool {
    let mut node = call;
    while let Some(parent) = node.parent() {
        match parent.kind() {
            k if k == PAREN_EXPR || k == PREFIX_EXPR => node = parent,
            k if k == BINARY_EXPR => {
                return operation(parent).is_some_and(|op| op.operator == "&&");
            }
            _ => return false,
        }
    }
    false
}
