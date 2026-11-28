use tx0_cpp::kind::{ARRAY_DECLARATOR, COMPOUND_STMT, NAME_REF};

use crate::cxx::const_object;
use crate::facts::name_of;
use crate::scope::{DeclKind, Scopes};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;

/// Arrays whose length is a variable are a C feature that GCC and Clang accept in C++ as an
/// extension. A large or negative length overflows the stack without any error, and other
/// compilers reject the code. `std::vector` sizes at run time on the heap.
pub(crate) struct VariableLengthArray(RuleInfo);

impl VariableLengthArray {
    pub(crate) fn new() -> Self {
        Self(info(
            "variable-length-array",
            Tier::Recommended,
            Level::Warning,
            &["bug", "cwe-770"],
            "a local array has a length that is only known at run time, which standard C++ does not allow",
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

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains('[') {
            return;
        }
        let scopes = Scopes::of(cx);
        for array in cx.nodes_of(ARRAY_DECLARATOR) {
            let in_block = array
                .ancestors()
                .find(|a| a.kind() == tx0_cpp::kind::DECLARATION)
                .and_then(tx0_syntax::SyntaxNode::parent)
                .is_some_and(|p| p.kind() == COMPOUND_STMT);
            if !in_block {
                continue;
            }
            let Some(size) = array.children().last().filter(|s| s.kind() == NAME_REF) else { continue };
            let Some(decl) = scopes.decl_of(size) else { continue };
            let variable = matches!(decl.kind, DeclKind::Local | DeclKind::Parameter)
                && !const_object(&decl)
                && !crate::cxx::has_keyword(decl.specifiers, tx0_cpp::kind::CONSTEXPR_KW);
            if !variable || !decl.certain() {
                continue;
            }
            let name = name_of(decl.name);
            cx.report(array, format!("the array's length `{name}` is a variable"))
                .note("use `std::vector`, or a constant length")
                .emit();
        }
    }
}
