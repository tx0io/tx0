use tx0_config::{Level, RuleInfo, Tier};
use tx0_java::kind::{BINARY_EXPR, INT_KW, METHOD_DECL, PRIMITIVE_TYPE, RETURN_STMT};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::decl::{is_method, return_type};
use crate::scope::Scopes;
use crate::syntax::{enclosing, one_line, operation, unparen};
use crate::types::{Type, type_of, unbox};

/// `return this.size - other.size;` in `compareTo` overflows when the two values are far
/// apart: `Integer.MAX_VALUE - (-1)` wraps around to a negative number, and the larger value
/// is reported as smaller. `Integer.compare(this.size, other.size)` compares without
/// arithmetic.
///
/// Reported in `compareTo` and `compare` methods that return the difference of an `int`
/// or `long` value and one of an unknown or the same type; differences of `char`, `byte` and `short` values cannot overflow and
/// are left alone.
pub(crate) struct CompareSubtraction(RuleInfo);

impl CompareSubtraction {
    pub(crate) fn new() -> Self {
        Self(info(
            "compare-subtraction",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "a comparison method returns a difference of two numbers, which can overflow and flip the sign",
        ))
    }
}

impl Default for CompareSubtraction {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for CompareSubtraction {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[RETURN_STMT])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        for ret in cx.nodes_of(RETURN_STMT) {
            let Some(value) = ret.first_child().map(unparen).filter(|v| v.kind() == BINARY_EXPR) else {
                continue;
            };
            let Some(op) = operation(value).filter(|op| op.operator == "-") else { continue };
            let wide = |n: SyntaxNode<'_>| {
                type_of(&scopes, n).map(unbox).is_some_and(|t| t == Type::Int || t == Type::Long)
            };
            let narrow = |n: SyntaxNode<'_>| {
                type_of(&scopes, n).map(unbox).is_some_and(|t| !(t == Type::Int || t == Type::Long))
            };
            if (narrow(op.left) || !wide(op.right)) && (narrow(op.right) || !wide(op.left)) {
                continue;
            }
            let method = enclosing(ret).find(|a| a.kind() == METHOD_DECL);
            if !method.is_some_and(is_comparison_method) {
                continue;
            }
            let text = one_line(cx, value);
            cx.report(value, format!("`{text}` can overflow and give the wrong sign"))
                .note("`Integer.compare` and `Long.compare` compare without arithmetic")
                .emit();
        }
    }
}

/// Whether a method is `int compareTo(x)` or `int compare(x, y)`.
pub(super) fn is_comparison_method(method: SyntaxNode<'_>) -> bool {
    let returns_int =
        return_type(method).is_some_and(|t| t.kind() == PRIMITIVE_TYPE && t.child_token(INT_KW).is_some());
    returns_int && (is_method(method, "compareTo", 1) || is_method(method, "compare", 2))
}
