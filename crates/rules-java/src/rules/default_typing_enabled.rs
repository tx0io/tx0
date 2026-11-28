use tx0_config::{Level, RuleInfo, Tier};
use tx0_java::kind::{ANNOTATION, ANNOTATION_ARGS, ELEMENT_VALUE_PAIR};
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use super::support::{annotation_name, calls_named};

/// Jackson's default typing without a validator, switched on by `enableDefaultTyping()`,
/// and `@JsonTypeInfo(use = Id.CLASS)` let the JSON name the class to create. A document can then name a class whose construction or setters do
/// something harmful, a well-known way into many applications.
pub(crate) struct DefaultTypingEnabled(RuleInfo);

impl DefaultTypingEnabled {
    pub(crate) fn new() -> Self {
        Self(info(
            "default-typing-enabled",
            Tier::Recommended,
            Level::Warning,
            &["security", "cwe-502"],
            "JSON input is allowed to name the Java class it is turned into",
        ))
    }
}

impl Default for DefaultTypingEnabled {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for DefaultTypingEnabled {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[tx0_java::kind::METHOD_CALL, ANNOTATION])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut found = Vec::new();
        for (node, call) in calls_named(cx, &["enableDefaultTyping", "enableDefaultTypingAsProperty"]) {
            if call.receiver.is_some() {
                found.push(node);
            }
        }
        for annotation in cx.nodes_of(ANNOTATION) {
            if annotation_name(annotation) != Some("JsonTypeInfo") {
                continue;
            }
            let Some(args) = annotation.child(ANNOTATION_ARGS) else { continue };
            let by_class = args.children().any(|pair| {
                pair.kind() == ELEMENT_VALUE_PAIR
                    && pair.first_token().is_some_and(|t| t.text() == b"use")
                    && pair.last_token().is_some_and(|t| t.text() == b"CLASS" || t.text() == b"MINIMAL_CLASS")
            });
            if by_class {
                found.push(annotation);
            }
        }
        found.sort_by_key(|n| n.text_range().start);
        for node in found {
            cx.report(node, "the JSON input decides which class is created")
                .note(
                    "a fixed set of subtypes, as with `Id.NAME` and `@JsonSubTypes`, keeps other classes out",
                )
                .emit();
        }
    }
}
