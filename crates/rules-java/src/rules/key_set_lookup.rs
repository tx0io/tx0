use tx0_config::{Level, RuleInfo, Tier};
use tx0_java::kind::{DECLARATOR, FOREACH_STMT, LOCAL_VAR_DECL, METHOD_CALL, NAME};
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::{Call, same_tokens, unparen};

/// `for (K key : map.keySet()) { use(map.get(key)); }` looks up every key a second time.
/// Iterating over `map.entrySet()` gives the key and the value together.
///
/// Reported when the body of a loop over `m.keySet()` calls `m.get(key)` with the loop's
/// variable, on the same map written the same way.
pub(crate) struct KeySetLookup(RuleInfo);

impl KeySetLookup {
    pub(crate) fn new() -> Self {
        Self(info(
            "key-set-lookup",
            Tier::Recommended,
            Level::Warning,
            &["performance"],
            "a loop over the keys of a map looks up each value with `get`",
        ))
    }
}

impl Default for KeySetLookup {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for KeySetLookup {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut found = Vec::new();
        for stmt in cx.nodes_of(FOREACH_STMT) {
            let Some(local) = stmt.child(LOCAL_VAR_DECL) else { continue };
            let Some(key) = local.child(DECLARATOR).and_then(|d| d.child(NAME)) else { continue };
            let mut parts = stmt.children().skip(1);
            let (Some(source), Some(body)) = (parts.next(), parts.next()) else { continue };
            let Some(keys) = Call::of(unparen(source)).filter(|c| c.named("keySet") && c.arg_count() == 0)
            else {
                continue;
            };
            let Some(map) = keys.receiver else { continue };
            let lookup =
                body.descendants().filter(|d| d.kind() == METHOD_CALL).filter_map(Call::of).find(|c| {
                    c.named("get")
                        && c.receiver.is_some_and(|r| same_tokens(r, map))
                        && c.arg_count() == 1
                        && c.arguments().next().map(unparen).is_some_and(|a| a.text() == key.text())
                });
            if let Some(lookup) = lookup {
                found.push((source, lookup.args));
            }
        }
        for (source, _) in found {
            cx.report(source, "each value of this map is looked up again inside the loop")
                .note("iterating over `entrySet()` gives keys and values together")
                .emit();
        }
    }
}
