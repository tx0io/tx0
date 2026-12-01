use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::{
    COMP_FOR, DICT_ENTRY, DICT_EXPR, DOUBLE_STAR_PARAM, FOR_STMT, INT, LIST_EXPR, LITERAL, NAME,
    STARRED_EXPR, TUPLE_EXPR,
};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::api::{qualified, sole_value};
use crate::scope::{BindingKind, Scopes, Target};
use crate::syntax::{string_value, unparen};

/// `for key, value in options:` over a dict iterates over its keys alone, and unpacks each
/// key into the two names: a string key of another length than two raises `ValueError`,
/// any other key `TypeError`. `options.items()` gives the pairs of keys and values.
///
/// Reported is a `for` statement or comprehension with a tuple of two or more names as its
/// target, over a dict it knows: the `**` parameter of the function, `os.environ`, a dict
/// display, or a name bound only to a dict display. For a display, its first key must be
/// a number or a string literal whose length differs from the number of names, since the
/// first iteration unpacks it.
pub(crate) struct DictUnpackedAsPairs(RuleInfo);

impl DictUnpackedAsPairs {
    pub(crate) fn new() -> Self {
        Self(info(
            "dict-unpacked-as-pairs",
            Tier::Strict,
            Level::Warning,
            &["bug"],
            "a loop unpacks the keys of a dict as if they were pairs of keys and values",
        ))
    }
}

impl Default for DictUnpackedAsPairs {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for DictUnpackedAsPairs {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[FOR_STMT, COMP_FOR])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut loops: Vec<SyntaxNode<'_>> = cx.nodes_of(FOR_STMT).chain(cx.nodes_of(COMP_FOR)).collect();
        loops.sort_by_key(|n| n.id());
        let mut scopes = None;
        for node in loops {
            let mut parts = node.children();
            let (Some(target), Some(iterable)) = (parts.next().map(unparen), parts.next().map(unparen))
            else {
                continue;
            };
            if target.kind() != TUPLE_EXPR && target.kind() != LIST_EXPR {
                continue;
            }
            let names = target.children().count();
            if names < 2 || target.children().any(|t| t.kind() == STARRED_EXPR) {
                continue;
            }
            let scopes = scopes.get_or_insert_with(|| Scopes::of(cx));
            let Some(dict) = known_dict(scopes, iterable, names) else { continue };
            let text = cx.one_line(iterable);
            cx.report(
                iterable,
                format!("iterating over {dict} `{text}` gives its keys, not pairs of keys and values"),
            )
            .note(format!("iterate over `{text}.items()` to get the pairs"))
            .emit();
        }
    }
}

/// What dict an expression is, if a loop over it unpacking `names` names must fail.
fn known_dict(scopes: &Scopes<'_>, expr: SyntaxNode<'_>, names: usize) -> Option<&'static str> {
    if expr.kind() == DICT_EXPR {
        return first_key_breaks(expr, names).then_some("the dict");
    }
    if expr.kind() != NAME {
        return (qualified(scopes, expr).as_deref() == Some("os.environ")).then_some("the mapping");
    }
    if qualified(scopes, expr).as_deref() == Some("os.environ") {
        return Some("the mapping");
    }
    let Target::Variable(var) = scopes.resolve(expr) else { return None };
    let mut bindings = scopes.bindings(var);
    let (Some(binding), None) = (bindings.next(), bindings.next()) else { return None };
    if binding.kind == BindingKind::Parameter && binding.node.kind() == DOUBLE_STAR_PARAM {
        return Some("the keyword arguments");
    }
    let value = sole_value(scopes, expr).map(unparen)?;
    (value.kind() == DICT_EXPR && first_key_breaks(value, names)).then_some("the dict")
}

/// Whether unpacking the first key of a dict display into `names` names fails.
fn first_key_breaks(dict: SyntaxNode<'_>, names: usize) -> bool {
    let Some(entry) = dict.children().next().filter(|e| e.kind() == DICT_ENTRY) else { return false };
    let Some(key) = entry.first_child().map(unparen) else { return false };
    if key.kind() == LITERAL {
        return key.first_token().is_some_and(|t| t.kind() == INT);
    }
    string_value(key).is_some_and(|v| !v.bytes && String::from_utf8_lossy(&v.value).chars().count() != names)
}
