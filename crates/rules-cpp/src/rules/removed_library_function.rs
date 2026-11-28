use tx0_cpp::kind::{NAME_REF, QUALIFIED_NAME, TEMPLATE_ID};

use crate::cxx::std_name;
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;

/// `std::random_shuffle`, `std::bind1st`, `std::bind2nd`, `std::ptr_fun`, `std::mem_fun`,
/// `std::mem_fun_ref`, `std::unary_function` and `std::binary_function` were deprecated in
/// C++11 and C++14 and removed in C++17. `std::shuffle` with a random engine, lambdas,
/// `std::bind` and `std::mem_fn` replace them.
pub(crate) struct RemovedLibraryFunction(RuleInfo);

impl RemovedLibraryFunction {
    pub(crate) fn new() -> Self {
        Self(info(
            "removed-library-function",
            Tier::Recommended,
            Level::Warning,
            &["smell"],
            "a function or class template is used that C++17 removed from the standard library",
        ))
    }
}

impl Default for RemovedLibraryFunction {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for RemovedLibraryFunction {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        const NAMES: [&str; 8] = [
            "random_shuffle",
            "bind1st",
            "bind2nd",
            "ptr_fun",
            "mem_fun",
            "mem_fun_ref",
            "unary_function",
            "binary_function",
        ];
        let text = cx.text();
        if !NAMES.iter().any(|n| text.contains(n)) {
            return;
        }
        for name in cx.nodes_of(QUALIFIED_NAME) {
            let Some(last) = name.children().last() else { continue };
            if last.kind() != NAME_REF && last.kind() != TEMPLATE_ID {
                continue;
            }
            let Some(found) = std_name(cx, name, &NAMES) else { continue };
            let instead = match found {
                "random_shuffle" => "`std::shuffle` with a random engine",
                "unary_function" | "binary_function" => {
                    "nothing: the typedefs it provides are no longer needed"
                }
                "mem_fun" | "mem_fun_ref" => "`std::mem_fn` or a lambda",
                _ => "a lambda or `std::bind`",
            };
            cx.report(name, format!("`std::{found}` was removed in C++17"))
                .note(format!("use {instead}"))
                .emit();
        }
    }
}
