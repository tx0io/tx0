use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::{ASSIGN_STMT, NAME};
use tx0_rule::{Context, Rule};

use crate::syntax::same_tokens;

use super::info;

/// `tmp = a; a = b; b = tmp` is the idiom of languages without tuple assignment; in Python
/// `a, b = b, a` swaps in one statement without the extra name.
pub(crate) struct SwapThroughTemporary(RuleInfo);

impl SwapThroughTemporary {
    pub(crate) fn new() -> Self {
        Self(info(
            "swap-through-temporary",
            Tier::All,
            Level::Note,
            &["style"],
            "two variables are swapped through a temporary in three statements, where `a, b = b, a` does it in one",
        ))
    }
}

impl Default for SwapThroughTemporary {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for SwapThroughTemporary {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for block in cx.nodes_of(tx0_python::kind::BLOCK).chain(cx.nodes_of(tx0_python::kind::MODULE)) {
            // Each statement taken apart once, for the three windows it is in.
            let statements: Vec<_> = block.children().map(|s| (s, pair(s))).collect();
            for window in statements.windows(3) {
                let [(first, first_pair), (_, second_pair), (_, third_pair)] = window else { continue };
                let (Some((tmp, a)), Some((a2, b)), Some((b2, tmp2))) =
                    (*first_pair, *second_pair, *third_pair)
                else {
                    continue;
                };
                if same_tokens(a, a2) && same_tokens(b, b2) && same_tokens(tmp, tmp2) && !same_tokens(a, b) {
                    cx.report(*first, "these three statements swap two values; `a, b = b, a` does it in one")
                        .emit();
                }
            }
        }
    }
}

/// The target and value of a plain assignment of a name, whose value is a name, attribute
/// or subscript.
fn pair(s: tx0_syntax::SyntaxNode<'_>) -> Option<(tx0_syntax::SyntaxNode<'_>, tx0_syntax::SyntaxNode<'_>)> {
    if s.kind() != ASSIGN_STMT {
        return None;
    }
    let mut parts = s.children();
    let (t, v) = (parts.next()?, parts.next()?);
    let plain = parts.next().is_none()
        && t.kind() == NAME
        && (v.kind() == NAME
            || v.kind() == tx0_python::kind::ATTRIBUTE_EXPR
            || v.kind() == tx0_python::kind::SUBSCRIPT_EXPR);
    plain.then_some((t, v))
}
