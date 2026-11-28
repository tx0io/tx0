use tx0_config::{Level, RuleInfo, Tier};
use tx0_java::kind::CLASS_BODY;
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use super::support::news_of;
use crate::scope::Scopes;

/// `Vector`, `Hashtable`, `Stack` and `StringBuffer` lock on every call. Code that uses them
/// from one thread pays for that each time, and code that shares them between threads still
/// needs its own locking for anything that takes more than one call. `ArrayList`, `HashMap`,
/// `ArrayDeque` and `StringBuilder` do the same work without the locks.
pub(crate) struct LegacySynchronizedClass(RuleInfo);

impl LegacySynchronizedClass {
    pub(crate) fn new() -> Self {
        Self(info(
            "legacy-synchronized-class",
            Tier::Strict,
            Level::Warning,
            &["performance"],
            "a collection or buffer that locks on every call is created",
        ))
    }
}

impl Default for LegacySynchronizedClass {
    fn default() -> Self {
        Self::new()
    }
}

const CLASSES: [(&str, &str, &str); 4] = [
    ("Vector", "java.util.Vector", "ArrayList"),
    ("Hashtable", "java.util.Hashtable", "HashMap"),
    ("Stack", "java.util.Stack", "ArrayDeque"),
    ("StringBuffer", "java.lang.StringBuffer", "StringBuilder"),
];

impl Rule for LegacySynchronizedClass {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[tx0_java::kind::NEW_EXPR]).tokens(&["Vector", "Hashtable", "Stack", "StringBuffer"])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        let mut found = Vec::new();
        for expr in news_of(cx, &["Vector", "Hashtable", "Stack", "StringBuffer"]) {
            if expr.child(CLASS_BODY).is_some() {
                continue;
            }
            let name = expr.child(tx0_java::kind::CLASS_TYPE).and_then(|t| {
                t.child_tokens().filter(|n| tx0_java::kind::NAME_TOKENS.contains(n.kind())).last()
            });
            let Some(name) = name else { continue };
            let Some((simple, qualified, instead)) =
                CLASSES.iter().find(|(s, ..)| name.text() == s.as_bytes())
            else {
                continue;
            };
            if scopes.type_is(name.text(), qualified) {
                found.push((expr, *simple, *instead));
            }
        }
        for (expr, simple, instead) in found {
            cx.report(expr, format!("`{simple}` locks on every call"))
                .note(format!("`{instead}` does the same work without locking"))
                .emit();
        }
    }
}
