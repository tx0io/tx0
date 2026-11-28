use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use tx0_java::kind::METHOD_DECL;

use super::facts::{annotation_value, annotations_named};

/// A handler method with `@RequestMapping("/transfer")` and no `method` answers `GET` as
/// well as `POST`. An action that changes state then also runs from a link or an image
/// tag, where protection against cross-site request forgery usually does not apply
/// (CWE-352). `@GetMapping`, `@PostMapping` or `method = ...` limit it to what is meant.
///
/// Reported is `@RequestMapping` without `method` on a method.
pub(crate) struct AnyHttpMethodMapping(RuleInfo);

impl AnyHttpMethodMapping {
    pub(crate) fn new() -> Self {
        Self(info(
            "any-http-method-mapping",
            Tier::Strict,
            Level::Warning,
            &["security", "cwe-352"],
            "a request handler is mapped without naming its HTTP methods, so it answers all of them",
        ))
    }
}

impl Default for AnyHttpMethodMapping {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for AnyHttpMethodMapping {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[METHOD_DECL])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut found = Vec::new();
        for method in cx.nodes_of(METHOD_DECL) {
            for mapping in annotations_named(method, &["RequestMapping"]) {
                if annotation_value(mapping, "method").is_none() {
                    found.push((mapping, "this handler answers every HTTP method"));
                }
            }
        }
        for (node, message) in found {
            cx.report(node, message).emit();
        }
    }
}
