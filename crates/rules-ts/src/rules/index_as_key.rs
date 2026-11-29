use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};
use tx0_ts::kind::{
    ARROW_FUNCTION, FUNCTION_EXPR, JSX_ATTRIBUTE, NAME, NAME_REF, PARAM, PARAM_LIST, TEMPLATE_EXPR,
};

use super::info;
use crate::jsx::{attribute_name, expression_value};
use crate::scope::{Scopes, Target};
use crate::syntax::{callee_name, recovered, unparen};

/// `items.map((item, i) => <Row key={i} />)`: a key made from the position in the list
/// stays with the position, not with the item. When items are inserted, removed or
/// reordered, React gives the state of one item to another. An id of the item keeps them
/// apart.
///
/// Reported are `key` attributes whose value is the second parameter of the callback of a
/// `map` call, alone or in a template. Lists that never change order can use the index
/// safely, which is why the rule is strict.
pub(crate) struct IndexAsKey(RuleInfo);

impl IndexAsKey {
    pub(crate) fn new() -> Self {
        Self(info(
            "index-as-key",
            Tier::Strict,
            Level::Warning,
            &["smell"],
            "a list element's `key` is its index in the array",
        ))
    }
}

impl Default for IndexAsKey {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for IndexAsKey {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[JSX_ATTRIBUTE])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut scopes = None;
        for attr in cx.nodes_of(JSX_ATTRIBUTE) {
            if attribute_name(attr).as_deref() != Some("key") {
                continue;
            }
            let Some(value) = expression_value(attr).map(unparen) else { continue };
            let name = if value.kind() == NAME_REF {
                Some(value)
            } else if value.kind() == TEMPLATE_EXPR {
                let mut names = value.children().filter(|c| c.kind() == NAME_REF);
                match (names.next(), names.next()) {
                    (Some(n), None) if value.children().count() == 1 => Some(n),
                    _ => None,
                }
            } else {
                None
            };
            let Some(name) = name else { continue };
            let scopes = scopes.get_or_insert_with(|| Scopes::of(cx));
            let Target::Variable(var) = scopes.resolve(name) else { continue };
            let Some(binding) = scopes.bindings(var).next() else { continue };
            let param = binding.node;
            let Some(list) = param.parent().filter(|l| param.kind() == PARAM && l.kind() == PARAM_LIST)
            else {
                continue;
            };
            let second = list.children().filter(|p| p.kind() == PARAM).nth(1) == Some(param);
            let callback = list.parent().filter(|f| f.kind() == ARROW_FUNCTION || f.kind() == FUNCTION_EXPR);
            let call =
                callback.and_then(tx0_syntax::SyntaxNode::parent).and_then(tx0_syntax::SyntaxNode::parent);
            let in_map = call.is_some_and(|c| callee_name(c) == Some("map"));
            if !second || !in_map || param.child(NAME).is_none() || recovered(attr) {
                continue;
            }
            cx.report(attr, "this key is the position in the list, which does not follow the item").emit();
        }
    }
}
