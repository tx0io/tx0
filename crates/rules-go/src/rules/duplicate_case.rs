use tx0_config::{Level, RuleInfo, Tier};
use tx0_go::kind::{CASE_CLAUSE, EXPR_LIST, SWITCH_STMT};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::syntax::{may_vary_besides_len, one_line, same_tokens, unparen};

/// `case a, b, a:`: a case expression that repeats an earlier one of the same switch never
/// matches, because the earlier one is tested first and matches the same values.
///
/// The compiler already rejects duplicate constants, so what is left are expressions with
/// variables, which are just as wrong. Case expressions are evaluated in order until one
/// matches, so the comparison stops at the first one that receives or calls anything but
/// `len` and `cap`, since it could change what later ones read. Type switches are left to
/// the compiler.
pub(crate) struct DuplicateCase(RuleInfo);

impl DuplicateCase {
    pub(crate) fn new() -> Self {
        Self(info(
            "duplicate-case",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "a case of a switch repeats an earlier one",
        ))
    }
}

impl Default for DuplicateCase {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for DuplicateCase {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[SWITCH_STMT])
    }

    fn check(&self, cx: &mut Context<'_>) {
        for switch in cx.nodes_of(SWITCH_STMT) {
            let cases = switch
                .children()
                .filter(|n| n.kind() == CASE_CLAUSE)
                .filter_map(|clause| clause.child(EXPR_LIST))
                .flat_map(SyntaxNode::children)
                .map(unparen);
            let mut seen: Vec<SyntaxNode<'_>> = Vec::new();
            for case in cases {
                if may_vary_besides_len(case) {
                    break;
                }
                match seen.iter().find(|earlier| same_tokens(**earlier, case)) {
                    Some(&earlier) => {
                        let text = one_line(cx, case);
                        cx.report(
                            case,
                            format!("`{text}` is already a case of this switch, so it never matches here"),
                        )
                        .label(earlier, "first case here")
                        .emit();
                    }
                    None => seen.push(case),
                }
            }
        }
    }
}
