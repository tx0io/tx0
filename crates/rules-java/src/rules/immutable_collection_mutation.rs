use tx0_config::{Level, RuleInfo, Tier};
use tx0_java::kind::{DECLARATOR, LOCAL_VAR_DECL, METHOD_CALL};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;

use super::facts::static_call;
use super::info;
use super::support::initializer;
use crate::scope::Scopes;
use crate::syntax::{Call, recovered, unparen};

/// `List.of(...)`, `Collections.emptyList()`, `Collections.unmodifiableMap(...)` and their
/// kin return collections that throw an `UnsupportedOperationException` on every change.
/// `Arrays.asList` returns a list of fixed size: it can `set` elements but not `add` or
/// `remove` them. The documentation of each factory says so. A local variable that holds
/// one of them and is changed later fails at that line.
///
/// Reported is a call that adds, removes, puts, sets, sorts or clears on a local variable
/// that is initialized with one of these factories and never assigned again.
pub(crate) struct ImmutableCollectionMutation(RuleInfo);

impl ImmutableCollectionMutation {
    pub(crate) fn new() -> Self {
        Self(info(
            "immutable-collection-mutation",
            Tier::Default,
            Level::Error,
            &["bug"],
            "a collection from an unmodifiable or fixed-size factory is changed, which throws",
        ))
    }
}

impl Default for ImmutableCollectionMutation {
    fn default() -> Self {
        Self::new()
    }
}

/// Factories of unmodifiable collections, by class.
const UNMODIFIABLE: [(&str, &[&str]); 4] = [
    ("java.util.List", &["of", "copyOf"]),
    ("java.util.Set", &["of", "copyOf"]),
    ("java.util.Map", &["of", "copyOf", "ofEntries"]),
    (
        "java.util.Collections",
        &[
            "emptyList",
            "emptySet",
            "emptyMap",
            "singletonList",
            "singleton",
            "singletonMap",
            "unmodifiableList",
            "unmodifiableSet",
            "unmodifiableMap",
            "unmodifiableCollection",
            "unmodifiableSortedSet",
            "unmodifiableSortedMap",
        ],
    ),
];

/// Methods that change a collection.
const CHANGES: [&str; 17] = [
    "add",
    "addAll",
    "remove",
    "removeAll",
    "removeIf",
    "retainAll",
    "clear",
    "put",
    "putAll",
    "putIfAbsent",
    "compute",
    "computeIfAbsent",
    "computeIfPresent",
    "merge",
    "set",
    "sort",
    "replaceAll",
];

/// Methods that change the size of a list.
const RESIZES: [&str; 7] = ["add", "addAll", "remove", "removeAll", "removeIf", "retainAll", "clear"];

impl Rule for ImmutableCollectionMutation {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[LOCAL_VAR_DECL])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        let mut found = Vec::new();
        for decl in cx.nodes_of(LOCAL_VAR_DECL) {
            for declarator in decl.children().filter(|c| c.kind() == DECLARATOR) {
                let Some(init) = initializer(declarator) else { continue };
                let Some((factory, fixed_size)) = factory(&scopes, init) else { continue };
                let Some(var) = scopes.variables().find(|v| v.node == declarator) else { continue };
                let mut calls = Vec::new();
                let mut reassigned = false;
                for reference in scopes.references(var) {
                    let name = reference.parent();
                    let Some(parent) = name.parent() else { continue };
                    if super::facts::changed_by(parent) == Some(name) {
                        reassigned = true;
                        break;
                    }
                    if parent.kind() == METHOD_CALL
                        && let Some(call) = Call::of(parent)
                        && call.receiver == Some(name)
                    {
                        let list: &[&str] = if fixed_size { &RESIZES } else { &CHANGES };
                        if list.iter().any(|m| call.named(m)) {
                            calls.push(parent);
                        }
                    }
                }
                if reassigned {
                    continue;
                }
                for call in calls {
                    if !recovered(call) {
                        found.push((call, factory.clone()));
                    }
                }
            }
        }
        for (call, factory) in found {
            cx.report(
                call,
                format!("this collection comes from `{factory}`, which does not allow this change"),
            )
            .emit();
        }
    }
}

/// The name of the factory that creates an unmodifiable or fixed-size collection, and
/// whether it is only fixed in size.
fn factory(scopes: &Scopes<'_>, init: SyntaxNode<'_>) -> Option<(String, bool)> {
    let init = unparen(init);
    let call = Call::of(init)?;
    let name = String::from_utf8_lossy(call.name.text()).into_owned();
    if static_call(scopes, init, "java.util.Arrays", &["asList"]) {
        return Some(("Arrays.asList".to_owned(), true));
    }
    for (class, methods) in UNMODIFIABLE {
        if static_call(scopes, init, class, methods) {
            let simple = class.rsplit('.').next().unwrap_or(class);
            return Some((format!("{simple}.{name}"), false));
        }
    }
    None
}
