use tx0_cpp::kind::{BINARY_EXPR, DECLARATION, FIELD_EXPR, FOR_RANGE_STMT, INIT_DECLARATOR, NAME, NAME_REF};

use crate::cxx::{HEAVY, MemberCall, std_type};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;

/// `for (std::string s : names)` copies every element. When the body does not change the copy,
/// `const std::string &s` reads the elements where they are. Loop variables the body assigns,
/// changes with a member function, moves from or passes on are left alone.
pub(crate) struct RangeForCopiesElement(RuleInfo);

impl RangeForCopiesElement {
    pub(crate) fn new() -> Self {
        Self(info(
            "range-for-copies-element",
            Tier::Recommended,
            Level::Warning,
            &["performance"],
            "a range `for` copies each string or container element into a loop variable that is only read",
        ))
    }
}

impl Default for RangeForCopiesElement {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for RangeForCopiesElement {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        const READS: [&[u8]; 12] = [
            b"size", b"empty", b"length", b"c_str", b"data", b"begin", b"end", b"find", b"count", b"at",
            b"front", b"back",
        ];
        for statement in cx.nodes_of(FOR_RANGE_STMT) {
            let Some(declaration) = statement.child(DECLARATION) else { continue };
            let Some(kind) = std_type(cx, declaration.child(tx0_cpp::kind::SPECIFIERS), &HEAVY) else {
                continue;
            };
            let Some(name) = declaration
                .child(INIT_DECLARATOR)
                .and_then(tx0_syntax::SyntaxNode::first_child)
                .filter(|d| d.kind() == NAME)
            else {
                continue;
            };
            let Some(body) = statement.children().last() else { continue };
            let uses: Vec<_> =
                body.descendants().filter(|n| n.kind() == NAME_REF && n.text() == name.text()).collect();
            let read_only = !uses.is_empty()
                && uses.iter().all(|u| {
                    let Some(parent) = u.parent() else { return false };
                    match parent.kind() {
                        k if k == FIELD_EXPR => {
                            parent.parent().and_then(MemberCall::of).is_some_and(|c| READS.contains(&c.name))
                        }
                        k if k == BINARY_EXPR => crate::syntax::operation(parent).is_some_and(|o| {
                            [tx0_cpp::kind::EQ2, tx0_cpp::kind::NEQ, tx0_cpp::kind::LT, tx0_cpp::kind::GT]
                                .contains(&o.op())
                                || (o.op() == tx0_cpp::kind::LT2 && o.right == *u)
                        }),
                        _ => false,
                    }
                });
            if !read_only {
                continue;
            }
            let written = String::from_utf8_lossy(name.text());
            cx.report(
                declaration,
                format!("each element is copied into the `std::{kind}` `{written}` and only read"),
            )
            .note("declare the loop variable as `const` reference")
            .emit();
        }
    }
}
