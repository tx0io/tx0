use tx0_config::{Level, RuleInfo, Tier};
use tx0_diagnostics::{Applicability, Edit, Span};
use tx0_go::kind::{ELLIPSIS, IDENT, PARAM_DECL, PARAM_LIST, RESULT};
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::same_tokens;

/// `func move(x int, y int)`: Go lets adjacent parameters share their type, as in
/// `func move(x, y int)`, which is shorter and shows at a glance which parameters belong
/// together.
///
/// Two adjacent named parameters, or results, are reported when their types consist of
/// the same tokens and the first has one name. The fix removes the type of the first
/// parameter and is safe, since the signature stays the same.
pub(crate) struct UngroupedParameters(RuleInfo);

impl UngroupedParameters {
    pub(crate) fn new() -> Self {
        Self(info(
            "ungrouped-parameters",
            Tier::All,
            Level::Warning,
            &["style"],
            "adjacent parameters of the same type each repeat the type instead of sharing it",
        ))
    }
}

impl Default for UngroupedParameters {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for UngroupedParameters {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut lists: Vec<_> = cx.nodes_of(PARAM_LIST).collect();
        lists.extend(cx.nodes_of(RESULT));
        lists.sort_by_key(|l| l.text_range().start);
        for list in lists {
            let decls: Vec<_> = list.children().filter(|p| p.kind() == PARAM_DECL).collect();
            for pair in decls.windows(2) {
                let [first, second] = [pair[0], pair[1]];
                let names = first.child_tokens().filter(|t| t.kind() == IDENT).count();
                if names != 1
                    || second.child_tokens().all(|t| t.kind() != IDENT)
                    || first.child_token(ELLIPSIS).is_some()
                    // `job string, files ...string`: a variadic parameter cannot share its type
                    || second.child_token(ELLIPSIS).is_some()
                {
                    continue;
                }
                let (Some(a), Some(b)) = (first.children().last(), second.children().last()) else {
                    continue;
                };
                if !same_tokens(a, b) {
                    continue;
                }
                let Some(name) = first.child_token(IDENT) else { continue };
                let ty = cx.text_of(a).to_owned();
                let edit = Edit {
                    span: Span::new(name.text_range().end, a.text_range().end),
                    replacement: String::new(),
                };
                cx.report(first, format!("this parameter can share the type `{ty}` with the next one"))
                    .fix(Applicability::Safe, "share the type", vec![edit])
                    .emit();
            }
        }
    }
}
