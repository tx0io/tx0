use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use tx0_java::kind::{CLASS_DECL, FIELD_DECL, FINAL_KW, STATIC_KW};

use super::facts::annotations_named;
use crate::decl;

/// A servlet container creates one instance of a servlet and runs every request on it,
/// each on its own thread. A field that a request writes is seen, and overwritten, by the
/// requests running at the same time, which mixes up their data (CWE-362), as the servlet
/// specification's notes on concurrency say.
///
/// Reported is a non-static, non-final field of a class that extends `HttpServlet` or
/// `GenericServlet`. Fields that the container injects are left alone.
pub(crate) struct ServletInstanceField(RuleInfo);

impl ServletInstanceField {
    pub(crate) fn new() -> Self {
        Self(info(
            "shared-servlet-state",
            Tier::Recommended,
            Level::Warning,
            &["bug", "security", "cwe-362"],
            "a servlet keeps per-request data in a mutable field that every thread sees",
        ))
    }
}

impl Default for ServletInstanceField {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ServletInstanceField {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[CLASS_DECL])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut found = Vec::new();
        for class in cx.nodes_of(CLASS_DECL) {
            if !decl::has_supertype(class, "HttpServlet") && !decl::has_supertype(class, "GenericServlet") {
                continue;
            }
            for field in decl::members(class).filter(|m| m.kind() == FIELD_DECL) {
                if decl::has_modifier(field, STATIC_KW) || decl::has_modifier(field, FINAL_KW) {
                    continue;
                }
                if !annotations_named(
                    field,
                    &["Inject", "Autowired", "Resource", "EJB", "PersistenceContext"],
                )
                .is_empty()
                {
                    continue;
                }
                for declarator in field.children().filter(|c| c.kind() == tx0_java::kind::DECLARATOR) {
                    found.push((
                        declarator,
                        format!(
                            "`{}` is shared by all requests to this servlet",
                            decl::name_text(declarator)
                        ),
                    ));
                }
            }
        }
        for (node, message) in found {
            cx.report(node, message).emit();
        }
    }
}
