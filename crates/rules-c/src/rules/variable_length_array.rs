use tx0_c::kind::{ARRAY_DECLARATOR, DECLARATION, NAME, NAME_REF};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use super::parts::in_block;
use crate::scope::{DeclKind, Scopes};

/// `char buf[len];` in a function: the size of a variable-length array is only known at
/// run time, and it lives on the stack, so a large or hostile length overflows the stack
/// without any way to detect it. C11 made them optional. A fixed bound, or memory from
/// `malloc` that can be checked, is safer.
///
/// The length must read a variable or parameter of the function; a length written with
/// a macro or an enumerator is constant.
pub(crate) struct VariableLengthArray(RuleInfo);

impl VariableLengthArray {
    pub(crate) fn new() -> Self {
        Self(info(
            "variable-length-array",
            Tier::Recommended,
            Level::Warning,
            &["security", "cwe-770"],
            "a local array has a length computed at run time, which can overflow the stack",
        ))
    }
}

impl Default for VariableLengthArray {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for VariableLengthArray {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[ARRAY_DECLARATOR])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        for array in cx.nodes_of(ARRAY_DECLARATOR) {
            let Some(declaration) = array.ancestors().find(|a| a.kind() == DECLARATION) else { continue };
            if !in_block(declaration) || array.ancestors().any(|a| a.kind() == tx0_c::kind::PARAM_LIST) {
                continue;
            }
            let Some(length) = array.children().find(|c| c.kind() != NAME && c.kind() != ARRAY_DECLARATOR)
            else {
                continue;
            };
            let variable = std::iter::once(length)
                .chain(length.descendants())
                .filter(|n| n.kind() == NAME_REF)
                .any(|n| {
                    scopes.decl_of(n).is_some_and(|d| matches!(d.kind, DeclKind::Local | DeclKind::Parameter))
                });
            let in_sizeof = length.descendants().any(|n| n.kind() == tx0_c::kind::SIZEOF_EXPR);
            if !variable || in_sizeof || crate::syntax::has_directive(declaration) {
                continue;
            }
            cx.report(array, "this array's length is computed at run time and it is allocated on the stack")
                .note("bound the length with a constant, or allocate the memory with `malloc` and check it")
                .emit();
        }
    }
}
