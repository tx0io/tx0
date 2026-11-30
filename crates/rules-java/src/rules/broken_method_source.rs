use tx0_config::{Level, RuleInfo, Tier};
use tx0_java::kind::{CLASS_BODY, CLASS_DECL, METHOD_DECL, STATIC_KW};
use tx0_rule::{Context, Rule, Triggers};

use super::facts::{annotation_means, annotation_strings, annotation_value, annotations_named};
use super::info;
use crate::decl;
use crate::scope::Scopes;

/// A `JUnit` 5 `@ParameterizedTest` takes its arguments from the method that `@MethodSource`
/// names, or from a method of the test's own name when it names none. `JUnit` looks the
/// method up when the test runs: when there is no method of that name, or it is not
/// `static` while the class has the default lifecycle of one instance per test, the test
/// fails with a configuration error instead of running.
///
/// Reported, in a top-level class without supertypes and without `@TestInstance` (which
/// could inherit factory methods or allow instance ones), is a `@MethodSource` that names a
/// local method the class does not declare, or, in a class without annotations (a composed
/// annotation can carry `@TestInstance`), one that is not `static`. Names with a class
/// part, as `Other#cases`, are left alone.
pub(crate) struct BrokenMethodSource(RuleInfo);

impl BrokenMethodSource {
    pub(crate) fn new() -> Self {
        Self(info(
            "broken-method-source",
            Tier::Strict,
            Level::Error,
            &["bug", "test"],
            "a JUnit `@MethodSource` names a method that the class does not declare or that is not static, so the test cannot run",
        ))
    }
}

impl Default for BrokenMethodSource {
    fn default() -> Self {
        Self::new()
    }
}

const METHOD_SOURCE: [&str; 1] = ["org.junit.jupiter.params.provider.MethodSource"];

impl Rule for BrokenMethodSource {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[METHOD_DECL]).tokens(&["MethodSource"])
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !super::support::imports_from(cx, "org.junit.jupiter") {
            return;
        }
        let scopes = Scopes::of(cx);
        let mut found = Vec::new();
        for class in cx.nodes_of(CLASS_DECL) {
            let nested = class.parent().is_some_and(|p| p.kind() == CLASS_BODY);
            if nested
                || decl::supertypes(class).next().is_some()
                || !annotations_named(class, &["TestInstance"]).is_empty()
            {
                continue;
            }
            let bare = decl::annotations(class).next().is_none();
            let methods: Vec<_> = decl::members(class).filter(|m| m.kind() == METHOD_DECL).collect();
            for method in &methods {
                for source in annotations_named(*method, &["MethodSource"]) {
                    if !annotation_means(&scopes, source, &METHOD_SOURCE) {
                        continue;
                    }
                    let names = match annotation_value(source, "value") {
                        Some(value) => {
                            let Some(names) = annotation_strings(value) else { continue };
                            names
                        }
                        None => vec![decl::name_text(*method)],
                    };
                    for name in names {
                        let local = name.split('(').next().unwrap_or_default().trim();
                        if local.is_empty() || local.contains('#') || local.contains('.') {
                            continue;
                        }
                        let factories: Vec<_> = methods
                            .iter()
                            .filter(|m| {
                                decl::name(**m) == Some(local.as_bytes()) && decl::parameters(**m).is_empty()
                            })
                            .collect();
                        let declared = methods.iter().any(|m| decl::name(*m) == Some(local.as_bytes()));
                        let message = if !declared {
                            format!("the class declares no method `{local}` for this source")
                        } else if bare
                            && !factories.is_empty()
                            && factories.iter().all(|m| !decl::has_modifier(**m, STATIC_KW))
                        {
                            format!(
                                "`{local}` is not static, which JUnit requires of a factory in a class with one instance per test"
                            )
                        } else {
                            continue;
                        };
                        found.push((source, message));
                        break;
                    }
                }
            }
        }
        for (source, message) in found {
            cx.report(source, message)
                .note("the test fails with a configuration error instead of running")
                .emit();
        }
    }
}
