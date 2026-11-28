use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::{CALL_EXPR, EQ, FUNCTION_DEF, PARAM};
use tx0_rule::{Context, Rule};
use tx0_syntax::Element;

use crate::api::{callee_last, imports_from};

use super::info;

/// `x: int = Query(...)` mixes `FastAPI`'s metadata into the default, so the function cannot be
/// called normally and type checkers see a wrong default. `x: Annotated[int, Query()]` keeps
/// the type and the metadata together and leaves the default free. `FastAPI` recommends this
/// form.
pub(crate) struct DependencyWithoutAnnotated(RuleInfo);

impl DependencyWithoutAnnotated {
    pub(crate) fn new() -> Self {
        Self(info(
            "dependency-without-annotated",
            Tier::Strict,
            Level::Note,
            &["style"],
            "a FastAPI parameter gets `Depends`, `Query` or a similar marker as its default instead of through `Annotated`",
        ))
    }
}

impl Default for DependencyWithoutAnnotated {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for DependencyWithoutAnnotated {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !imports_from(cx, "fastapi") {
            return;
        }
        for def in cx.nodes_of(FUNCTION_DEF) {
            let Some(list) = def.child(tx0_python::kind::PARAMETERS) else { continue };
            for param in list.children().filter(|p| p.kind() == PARAM) {
                let Some(default) = param
                    .elements()
                    .skip_while(|e| !matches!(e, Element::Token(t) if t.kind() == EQ))
                    .find_map(Element::into_node)
                else {
                    continue;
                };
                let marker = default.kind() == CALL_EXPR
                    && matches!(
                        callee_last(default),
                        Some(
                            b"Depends"
                                | b"Query"
                                | b"Path"
                                | b"Body"
                                | b"Header"
                                | b"Cookie"
                                | b"Form"
                                | b"File"
                                | b"Security"
                        )
                    );
                if marker {
                    cx.report(
                        default,
                        "FastAPI markers read better inside `Annotated[...]` than as defaults",
                    )
                    .emit();
                }
            }
        }
    }
}
