use tx0_cpp::kind::SIZEOF_EXPR;

use crate::cxx::{HEAVY, by_value, std_type};
use crate::facts::name_of;
use crate::scope::Scopes;
use crate::syntax::unparen;
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;

/// `sizeof(v)` for a `std::vector` or `std::string` is the size of the handle, a few pointers,
/// whatever the number of elements; the element count is `v.size()` and the bytes
/// `v.size() * sizeof(v[0])`.
pub(crate) struct SizeofContainer(RuleInfo);

impl SizeofContainer {
    pub(crate) fn new() -> Self {
        Self(info(
            "sizeof-container",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "`sizeof` is applied to a standard container or string, which gives the size of the object and not of its elements",
        ))
    }
}

impl Default for SizeofContainer {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for SizeofContainer {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("sizeof") {
            return;
        }
        let scopes = Scopes::of(cx);
        for expr in cx.nodes_of(SIZEOF_EXPR) {
            let Some(operand) = expr.children().last().map(unparen) else { continue };
            let Some(decl) = scopes.decl_of(operand) else { continue };
            let Some(kind) = std_type(cx, decl.specifiers, &HEAVY).filter(|k| *k != "function") else {
                continue;
            };
            if !by_value(&decl) && !crate::cxx::is_reference(&decl) {
                continue;
            }
            let name = name_of(decl.name);
            cx.report(
                expr,
                format!("`sizeof` gives the size of the `std::{kind}` object `{name}`, not of its elements"),
            )
            .note("use `size()` for the number of elements")
            .emit();
        }
    }
}
