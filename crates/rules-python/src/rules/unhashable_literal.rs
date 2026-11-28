use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::{DICT_COMP, DICT_ENTRY, DICT_EXPR, LIST_COMP, LIST_EXPR, SET_COMP, SET_EXPR};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::syntax::unparen;

/// `{[1, 2]: "pair"}`, `{{"a": 1}}`: dict keys and set members must be hashable, and
/// lists, dicts and sets are not, so evaluating the display raises `TypeError`. A tuple
/// or a `frozenset` is the hashable form.
///
/// Reported are list, dict and set displays and comprehensions written as a key of a dict
/// display or comprehension, or as a member of a set display or comprehension.
pub(crate) struct UnhashableLiteral(RuleInfo);

impl UnhashableLiteral {
    pub(crate) fn new() -> Self {
        Self(info(
            "unhashable-literal",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "a list, dict or set is written as a dict key or set member",
        ))
    }
}

impl Default for UnhashableLiteral {
    fn default() -> Self {
        Self::new()
    }
}

fn kind_name(node: SyntaxNode<'_>) -> Option<&'static str> {
    match unparen(node).kind() {
        k if k == LIST_EXPR || k == LIST_COMP => Some("list"),
        k if k == DICT_EXPR || k == DICT_COMP => Some("dict"),
        k if k == SET_EXPR || k == SET_COMP => Some("set"),
        _ => None,
    }
}

impl Rule for UnhashableLiteral {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[DICT_ENTRY, SET_EXPR, SET_COMP])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut found: Vec<(SyntaxNode<'_>, &'static str, &'static str)> = Vec::new();
        for entry in cx.nodes_of(DICT_ENTRY) {
            if let Some(key) = entry.first_child()
                && let Some(kind) = kind_name(key)
            {
                found.push((key, kind, "dict key"));
            }
        }
        for set in cx.nodes_of(SET_EXPR) {
            for member in set.children() {
                if let Some(kind) = kind_name(member) {
                    found.push((member, kind, "set member"));
                }
            }
        }
        for comp in cx.nodes_of(SET_COMP) {
            let Some(element) = comp.first_child() else { continue };
            if let Some(what) = kind_name(element) {
                found.push((element, what, "set member"));
            }
        }
        found.sort_by_key(|(n, _, _)| n.id());
        for (node, kind, role) in found {
            cx.report(node, format!("a {kind} cannot be a {role}, so this raises `TypeError`"))
                .note("use a tuple or a `frozenset`")
                .emit();
        }
    }
}
