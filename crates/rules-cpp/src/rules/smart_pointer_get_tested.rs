use tx0_cpp::kind::{BINARY_EXPR, EQ2, IF_STMT, LITERAL, NEQ, PREFIX_EXPR, WHILE_STMT};
use tx0_diagnostics::{Applicability, Edit, Span};

use crate::cxx::{member_calls, std_type};
use crate::scope::Scopes;
use crate::syntax::{operation, unparen};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;

/// `p.get() != nullptr` and `if (p.get())` ask what `if (p)` asks; `std::unique_ptr` and
/// `std::shared_ptr` convert to `bool` directly. The fix drops `.get()`.
pub(crate) struct SmartPointerGetTested(RuleInfo);

impl SmartPointerGetTested {
    pub(crate) fn new() -> Self {
        Self(info(
            "smart-pointer-get-tested",
            Tier::Strict,
            Level::Note,
            &["style"],
            "a smart pointer is tested for null through `get()`, where the smart pointer itself converts to `bool`",
        ))
    }
}

impl Default for SmartPointerGetTested {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for SmartPointerGetTested {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let calls = member_calls(cx, &[b"get"]);
        if calls.is_empty() {
            return;
        }
        let scopes = Scopes::of(cx);
        for call in calls {
            let owner = scopes
                .decl_of(call.object)
                .is_some_and(|d| std_type(cx, d.specifiers, &["unique_ptr", "shared_ptr"]).is_some());
            if !owner || call.arguments().is_none_or(|a| !a.is_empty()) {
                continue;
            }
            let mut node = call.call;
            while let Some(p) = node.parent().filter(|p| p.kind() == tx0_cpp::kind::PAREN_EXPR) {
                node = p;
            }
            let Some(parent) = node.parent() else { continue };
            let tested = match parent.kind() {
                k if k == IF_STMT || k == WHILE_STMT => parent.children().next() == Some(node),
                k if k == PREFIX_EXPR => parent.child_token(tx0_cpp::kind::BANG).is_some(),
                k if k == BINARY_EXPR => operation(parent).is_some_and(|o| {
                    (o.op() == EQ2 || o.op() == NEQ) && {
                        let other = if o.left == node { o.right } else { o.left };
                        unparen(other).kind() == LITERAL && unparen(other).text() == b"nullptr"
                    }
                }),
                _ => false,
            };
            if !tested {
                continue;
            }
            let range = call.call.text_range();
            let replacement = cx.text_of(call.object).to_owned();
            cx.report(call.call, "the smart pointer is tested through `get()`")
                .fix(
                    Applicability::Safe,
                    "test the smart pointer itself",
                    vec![Edit { span: Span::new(range.start, range.end), replacement }],
                )
                .emit();
        }
    }
}
