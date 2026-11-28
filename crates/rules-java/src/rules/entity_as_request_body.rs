use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use tx0_java::kind::{CLASS_TYPE, METHOD_DECL};

use crate::decl;

/// Binding a request onto an entity fills every property the client sends, including the
/// ones the form never showed. A data transfer object with only the allowed fields stops
/// that.
///
/// Reported is a parameter marked `@RequestBody` or `@ModelAttribute` of a request
/// mapping method whose type is a class of this file annotated `@Entity`.
pub(crate) struct EntityAsRequestBody(RuleInfo);

impl EntityAsRequestBody {
    pub(crate) fn new() -> Self {
        Self(info(
            "entity-as-request-body",
            Tier::Recommended,
            Level::Warning,
            &["security", "cwe-915"],
            "a request handler binds request data straight onto a JPA entity, so clients can set fields they should not, such as ids or roles",
        ))
    }
}

impl Default for EntityAsRequestBody {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for EntityAsRequestBody {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mappings =
            ["RequestMapping", "GetMapping", "PostMapping", "PutMapping", "PatchMapping", "DeleteMapping"];
        let mut found = Vec::new();
        for method in cx.nodes_of(METHOD_DECL) {
            if !mappings.iter().any(|m| decl::annotated(method, m)) {
                continue;
            }
            for param in decl::parameters(method) {
                if !decl::annotated(param, "RequestBody") && !decl::annotated(param, "ModelAttribute") {
                    continue;
                }
                let Some(name) = param.child(CLASS_TYPE).and_then(decl::simple_name) else { continue };
                if super::local_types::declared(cx, name).is_some_and(|d| decl::annotated(d, "Entity")) {
                    found.push(param);
                }
            }
        }
        for param in found {
            cx.report(param, "request data is bound straight onto an entity").emit();
        }
    }
}
