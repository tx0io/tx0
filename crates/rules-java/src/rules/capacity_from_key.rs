use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use tx0_java::kind::{CLASS_TYPE, METHOD_REF, NEW_KW, TYPE_ARGS};

use super::support::calls_named;
use crate::scope::Scopes;
use crate::syntax::unparen;

/// `map.computeIfAbsent(key, ArrayList::new)` calls the constructor with the key. When the
/// key is an `Integer`, that picks the constructor that takes a capacity: key 1000000
/// allocates room for a million elements, and a negative key throws.
///
/// Reported is such a call with a constructor reference of a JDK collection on a map
/// variable declared with `Integer`, `Short`, `Byte` or `Character` keys.
pub(crate) struct CapacityFromKey(RuleInfo);

impl CapacityFromKey {
    pub(crate) fn new() -> Self {
        Self(info(
            "capacity-from-key",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "`computeIfAbsent` on a map with integer keys is given a collection constructor, which takes the key as the new collection's capacity",
        ))
    }
}

impl Default for CapacityFromKey {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for CapacityFromKey {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        let mut found = Vec::new();
        for (node, call) in calls_named(cx, &["computeIfAbsent"]) {
            if call.arg_count() != 2 {
                continue;
            }
            let Some(reference) = call.arguments().nth(1).map(unparen).filter(|a| a.kind() == METHOD_REF)
            else {
                continue;
            };
            if reference.last_token().is_none_or(|t| t.kind() != NEW_KW) {
                continue;
            }
            let class = reference
                .first_child()
                .and_then(tx0_syntax::SyntaxNode::first_token)
                .map(tx0_syntax::SyntaxToken::text);
            let collection = matches!(
                class,
                Some(
                    b"ArrayList"
                        | b"HashSet"
                        | b"HashMap"
                        | b"LinkedHashSet"
                        | b"LinkedHashMap"
                        | b"ArrayDeque"
                        | b"Vector"
                        | b"StringBuilder"
                )
            );
            if !collection {
                continue;
            }
            let key = call
                .receiver
                .and_then(|r| scopes.variable_of(r))
                .and_then(|v| v.ty)
                .filter(|t| t.kind() == CLASS_TYPE)
                .and_then(|t| t.children().filter(|c| c.kind() == TYPE_ARGS).last())
                .and_then(tx0_syntax::SyntaxNode::first_child)
                .and_then(crate::decl::simple_name);
            if matches!(key, Some(b"Integer" | b"Short" | b"Byte" | b"Character")) {
                found.push(node);
            }
        }
        for node in found {
            cx.report(node, "the integer key becomes the capacity of the new collection").emit();
        }
    }
}
