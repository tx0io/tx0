use tx0_config::{Level, RuleInfo, Tier};
use tx0_java::kind::{ANNOTATION_TYPE_DECL, CLASS_LITERAL};
use tx0_rule::{Context, Rule, Triggers};

use super::facts::{annotation_value, annotations_named};
use super::info;
use super::support::calls_named;
use crate::decl;
use crate::scope::Scopes;
use crate::syntax::{recovered, unparen};

/// Reflection sees only annotations with `RUNTIME` retention. An annotation type without a
/// `@Retention` is kept in the class file but not loaded, and `@Override` and
/// `@SuppressWarnings` are dropped by the compiler, as `java.lang.annotation.Retention`
/// documents. `method.isAnnotationPresent(Override.class)` is therefore always false.
///
/// Reported is `isAnnotationPresent`, `getAnnotation`, `getDeclaredAnnotation`,
/// `getAnnotationsByType` or `getDeclaredAnnotationsByType` with the class literal of
/// `Override`, `SuppressWarnings`, or an annotation type declared in this file whose
/// retention is not `RUNTIME`.
pub(crate) struct InvisibleAnnotationLookup(RuleInfo);

impl InvisibleAnnotationLookup {
    pub(crate) fn new() -> Self {
        Self(info(
            "invisible-annotation-lookup",
            Tier::Default,
            Level::Error,
            &["bug"],
            "reflection looks for an annotation that is not retained at run time, so it is never found",
        ))
    }
}

impl Default for InvisibleAnnotationLookup {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for InvisibleAnnotationLookup {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[tx0_java::kind::METHOD_CALL])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        let local: Vec<(Vec<u8>, bool)> = cx
            .nodes_of(ANNOTATION_TYPE_DECL)
            .filter_map(|d| {
                let name = decl::name(d)?.to_vec();
                let runtime = annotations_named(d, &["Retention"])
                    .iter()
                    .any(|r| annotation_value(*r, "value").is_some_and(|v| v.text().ends_with(b"RUNTIME")));
                Some((name, runtime))
            })
            .collect();
        let mut found = Vec::new();
        let methods = [
            "isAnnotationPresent",
            "getAnnotation",
            "getDeclaredAnnotation",
            "getAnnotationsByType",
            "getDeclaredAnnotationsByType",
        ];
        for (node, call) in calls_named(cx, &methods) {
            if call.arg_count() != 1 || call.receiver.is_none() || recovered(node) {
                continue;
            }
            let Some(literal) = call.arguments().next().map(unparen).filter(|a| a.kind() == CLASS_LITERAL)
            else {
                continue;
            };
            let name = literal
                .first_child()
                .and_then(|t| t.tokens().filter(|t| tx0_java::kind::NAME_TOKENS.contains(t.kind())).last());
            let Some(name) = name else { continue };
            let name = name.text();
            let source = (name == b"Override" && scopes.type_is(name, "java.lang.Override"))
                || (name == b"SuppressWarnings" && scopes.type_is(name, "java.lang.SuppressWarnings"));
            let invisible = local.iter().any(|(n, runtime)| n.as_slice() == name && !runtime);
            if source || invisible {
                found.push((literal, String::from_utf8_lossy(name).into_owned()));
            }
        }
        for (literal, name) in found {
            cx.report(
                literal,
                format!("`@{name}` is not retained at run time, so reflection never finds it"),
            )
            .emit();
        }
    }
}
