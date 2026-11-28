use tx0_config::{Level, RuleInfo, Tier};
use tx0_go::kind::{BLOCK, CALL_EXPR, FUNC_LIT, GT_EQ, LT_EQ, RETURN_STMT};
use tx0_rule::{Context, Rule};

use super::info;
use crate::scope::{self, Scopes};
use crate::syntax::{arguments, called, operator, statements, unparen};

/// `sort.Slice(s, func(i, j int) bool { return s[i] <= s[j] })`: the function must say
/// whether element `i` sorts strictly before element `j`. With `<=` two equal elements each
/// sort before the other, which breaks the ordering the algorithm relies on: the result may
/// be out of order, and `sort.SliceStable` no longer keeps equal elements in place.
///
/// Reported are calls of `sort.Slice` and `sort.SliceStable` whose function is a literal
/// whose only statement returns a comparison with `<=` or `>=`.
pub(crate) struct LessWithOrEqual(RuleInfo);

impl LessWithOrEqual {
    pub(crate) fn new() -> Self {
        Self(info(
            "less-with-or-equal",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "a sort's less function compares with `<=` or `>=`, which is not a strict order",
        ))
    }
}

impl Default for LessWithOrEqual {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for LessWithOrEqual {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !scope::imports(cx.tree(), b"sort") || !cx.text().contains("Slice") {
            return;
        }
        let scopes = Scopes::of(cx);
        for call in cx.nodes_of(CALL_EXPR) {
            if !matches!(called(&scopes, call), Some((b"sort", b"Slice" | b"SliceStable"))) {
                continue;
            }
            let Some(less) = arguments(call).get(1).map(|l| unparen(*l)).filter(|l| l.kind() == FUNC_LIT)
            else {
                continue;
            };
            let Some(body) = less.child(BLOCK) else { continue };
            let [only] = statements(body)[..] else { continue };
            if only.kind() != RETURN_STMT {
                continue;
            }
            let Some(value) = only.first_child().and_then(tx0_syntax::SyntaxNode::first_child).map(unparen)
            else {
                continue;
            };
            if matches!(operator(value), Some(op) if op == LT_EQ || op == GT_EQ) {
                cx.report(value, "`<=` and `>=` make equal elements sort before each other")
                    .note("compare with `<` or `>`")
                    .emit();
            }
        }
    }
}
