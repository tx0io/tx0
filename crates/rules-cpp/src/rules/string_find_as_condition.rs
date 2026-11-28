use tx0_cpp::kind::{
    AMP2, BANG, BINARY_EXPR, CONDITIONAL_EXPR, DO_STMT, FOR_STMT, IF_STMT, PIPE2, PREFIX_EXPR, WHILE_STMT,
};

use crate::cxx::{member_calls, std_type, text};
use crate::scope::Scopes;
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;

/// `find` returns a position, and `std::string::npos` when nothing is found; as a condition,
/// `npos` is true and a match at position 0 is false, the opposite of what `if (s.find(x))`
/// reads as. The result is compared with `std::string::npos`, or `contains` is used.
pub(crate) struct StringFindAsCondition(RuleInfo);

impl StringFindAsCondition {
    pub(crate) fn new() -> Self {
        Self(info(
            "string-find-as-condition",
            Tier::Default,
            Level::Error,
            &["bug"],
            "the result of a string's `find` is used as a condition, which is true when the text is missing and false when it is at the start",
        ))
    }
}

impl Default for StringFindAsCondition {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for StringFindAsCondition {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let calls = member_calls(cx, &[b"find", b"rfind"]);
        if calls.is_empty() {
            return;
        }
        let scopes = Scopes::of(cx);
        for call in calls {
            let mut node = call.call;
            while let Some(p) = node.parent().filter(|p| p.kind() == tx0_cpp::kind::PAREN_EXPR) {
                node = p;
            }
            let Some(parent) = node.parent() else { continue };
            let condition = match parent.kind() {
                k if [IF_STMT, WHILE_STMT, DO_STMT, FOR_STMT].contains(&k) => {
                    parent.children().any(|c| c == node) && parent.children().last() != Some(node)
                }
                k if k == PREFIX_EXPR => parent.child_token(BANG).is_some(),
                k if k == BINARY_EXPR => {
                    crate::syntax::operation(parent).is_some_and(|o| o.op() == AMP2 || o.op() == PIPE2)
                }
                k if k == CONDITIONAL_EXPR => parent.first_child() == Some(node),
                _ => false,
            };
            let string = scopes
                .decl_of(call.object)
                .is_some_and(|d| std_type(cx, d.specifiers, &["string", "string_view", "wstring"]).is_some());
            if !condition || !string {
                continue;
            }
            let object = text(cx, call.object);
            cx.report(
                call.call,
                format!("`{object}.find` is used as a condition, which is true when nothing is found"),
            )
            .note("compare the result with `std::string::npos`")
            .emit();
        }
    }
}
