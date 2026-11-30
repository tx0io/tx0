use tx0_config::{Level, RuleInfo, Tier};
use tx0_java::kind::{PARAM, PRIMITIVE_TYPE};
use tx0_rule::{Context, Rule, Triggers};

use super::facts::{annotation_simple_name, annotation_value, annotations_named};
use super::info;

/// A handler parameter bound with `required = false` is `null` when the request lacks the
/// value. A primitive such as `int` or `boolean` cannot hold `null`, so Spring rejects such
/// a request with an error instead of calling the handler, which is exactly the request the
/// parameter was made optional for. A wrapper type such as `Integer`, an `Optional`, or a
/// `defaultValue` keeps it working.
///
/// Reported is a primitive parameter (other than `boolean`, which Spring turns into
/// `false`) annotated `@RequestParam`, `@RequestHeader`, `@PathVariable`, `@CookieValue`
/// or `@RequestAttribute` with `required = false` and no `defaultValue`.
pub(crate) struct OptionalPrimitiveParameter(RuleInfo);

impl OptionalPrimitiveParameter {
    pub(crate) fn new() -> Self {
        Self(info(
            "optional-primitive-parameter",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "a Spring handler parameter marked as not required has a primitive type, so a request without the value fails",
        ))
    }
}

impl Default for OptionalPrimitiveParameter {
    fn default() -> Self {
        Self::new()
    }
}

const BINDINGS: [&str; 5] =
    ["RequestParam", "RequestHeader", "PathVariable", "CookieValue", "RequestAttribute"];

impl Rule for OptionalPrimitiveParameter {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[PARAM]).tokens(&["required"])
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !super::support::imports_from(cx, "org.springframework") {
            return;
        }
        let mut found = Vec::new();
        for param in cx.nodes_of(PARAM) {
            let Some(ty) = param.child(PRIMITIVE_TYPE) else { continue };
            if param.child_token(tx0_java::kind::DOT3).is_some()
                || param.child(tx0_java::kind::DIMS).is_some()
                || ty.last_token().is_some_and(|t| t.kind() == tx0_java::kind::BOOLEAN_KW)
            {
                continue;
            }
            for annotation in annotations_named(param, &BINDINGS) {
                let optional = annotation_value(annotation, "required").is_some_and(|v| v.text() == b"false");
                if optional && annotation_value(annotation, "defaultValue").is_none() {
                    found.push((ty, annotation));
                }
            }
        }
        for (ty, annotation) in found {
            let name = annotation_simple_name(annotation).map(String::from_utf8_lossy).unwrap_or_default();
            let ty_text = String::from_utf8_lossy(ty.text()).into_owned();
            cx.report(
                ty,
                format!(
                    "`{ty_text}` cannot be null, so a request without this optional `@{name}` value fails"
                ),
            )
            .label(annotation, "marked as not required")
            .note("use the wrapper type, an `Optional`, or give a `defaultValue`")
            .emit();
        }
    }
}
