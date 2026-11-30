use std::collections::HashMap;

use tx0_config::{Level, RuleInfo, Tier};
use tx0_java::kind::{CLASS_DECL, METHOD_DECL};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;

use super::facts::{annotation_means, annotation_strings, annotation_value, annotations_named};
use super::info;
use crate::decl;
use crate::scope::Scopes;

/// A `@Bean` method registers a bean under its method name, or under the names given in
/// `@Bean("name")`. Two `@Bean` methods of one class that end up with the same name define
/// one bean twice: Spring either keeps one of the definitions, so the other method never
/// runs and its object is missing where it was expected, or, as Spring Boot does by
/// default, refuses to start because a definition would be overridden.
///
/// Reported is the second `@Bean` method of a class whose name, or one of whose given
/// names, an earlier `@Bean` method of the class already uses. Methods with `@Profile` or a
/// `@Conditional...` annotation are left alone, since those are often alternatives of which
/// only one is active.
pub(crate) struct DuplicateBeanName(RuleInfo);

impl DuplicateBeanName {
    pub(crate) fn new() -> Self {
        Self(info(
            "duplicate-bean-name",
            Tier::Strict,
            Level::Error,
            &["bug"],
            "two `@Bean` methods of one class register beans under the same name, so one definition replaces the other or startup fails",
        ))
    }
}

impl Default for DuplicateBeanName {
    fn default() -> Self {
        Self::new()
    }
}

const BEAN: [&str; 1] = ["org.springframework.context.annotation.Bean"];

impl Rule for DuplicateBeanName {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[METHOD_DECL]).tokens(&["Bean"])
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !super::support::imports_from(cx, "org.springframework") {
            return;
        }
        let scopes = Scopes::of(cx);
        let mut found = Vec::new();
        for class in cx.nodes_of(CLASS_DECL) {
            let mut seen: HashMap<String, SyntaxNode<'_>> = HashMap::new();
            for method in decl::members(class).filter(|m| m.kind() == METHOD_DECL) {
                let Some(bean) = annotations_named(method, &["Bean"])
                    .into_iter()
                    .find(|a| annotation_means(&scopes, *a, &BEAN))
                else {
                    continue;
                };
                if decl::annotations(method).any(|a| a == b"Profile" || a.starts_with(b"Conditional")) {
                    continue;
                }
                let given = annotation_value(bean, "name").or_else(|| annotation_value(bean, "value"));
                let names = match given {
                    Some(value) => {
                        let Some(names) = annotation_strings(value) else { continue };
                        names
                    }
                    None => vec![decl::name_text(method)],
                };
                for name in names {
                    if let Some(first) = seen.get(&name) {
                        found.push((bean, *first, name));
                        break;
                    }
                    seen.insert(name, method);
                }
            }
        }
        for (bean, first, name) in found {
            cx.report(
                bean,
                format!("a bean named `{name}` is already defined by another `@Bean` method of this class"),
            )
            .label(first.child(tx0_java::kind::NAME).unwrap_or(first), "first defined here")
            .note("give one of the beans another name")
            .emit();
        }
    }
}
