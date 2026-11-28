use tx0_c::kind::{SIZEOF_EXPR, TYPE_NAME};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};

use super::{as_written, info};
use crate::scope::{DeclKind, Scopes};
use crate::syntax::unparen;
use crate::types::{Derived, derivations};

/// `void f(int a[10]) { ... sizeof a ... }`: a parameter declared as an array is a pointer,
/// so `sizeof` gives the size of a pointer and not of the array the declaration shows.
///
/// Only a parameter whose own declarator has the brackets counts; one whose type name
/// stands for an array type, declared in a header, is not seen.
pub(crate) struct SizeofArrayParameter(RuleInfo);

impl SizeofArrayParameter {
    pub(crate) fn new() -> Self {
        Self(info(
            "sizeof-array-parameter",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "`sizeof` is applied to a parameter declared as an array, which is a pointer",
        ))
    }
}

impl Default for SizeofArrayParameter {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for SizeofArrayParameter {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[SIZEOF_EXPR])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        for expr in cx.nodes_of(SIZEOF_EXPR) {
            let Some(operand) = expr.first_child().filter(|c| c.kind() != TYPE_NAME).map(unparen) else {
                continue;
            };
            let Some(decl) = scopes.decl_of(operand) else { continue };
            if decl.kind != DeclKind::Parameter || !decl.certain() {
                continue;
            }
            let array =
                decl.declarator.and_then(derivations).is_some_and(|d| d.first() == Some(&Derived::Array));
            if !array || !as_written(&scopes, expr) {
                continue;
            }
            let name = String::from_utf8_lossy(decl.name.text()).into_owned();
            cx.report(
                expr,
                format!("`sizeof` gives the size of a pointer here, since the parameter `{name}` is one"),
            )
            .label(decl.node, "declared as an array, which makes it a pointer")
            .note("pass the length of the array as a parameter of its own")
            .emit();
        }
    }
}
