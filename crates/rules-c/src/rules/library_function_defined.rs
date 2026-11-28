use tx0_c::kind::FUNCTION_DEF;
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;

/// `size_t strlen(const char *s) { ... }`: the names of the standard library's functions
/// are reserved; defining one replaces or clashes with the library's function, and the
/// compiler, which knows what the standard function does, may optimize calls on that
/// assumption. Freestanding code that provides the library itself is the exception.
pub(crate) struct LibraryFunctionDefined(RuleInfo);

impl LibraryFunctionDefined {
    pub(crate) fn new() -> Self {
        Self(info(
            "library-function-defined",
            Tier::Strict,
            Level::Warning,
            &["bug", "cwe-710"],
            "a function is defined with the name of a function of the C library",
        ))
    }
}

impl Default for LibraryFunctionDefined {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for LibraryFunctionDefined {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let found: Vec<_> = cx.nodes_of(FUNCTION_DEF).collect();
        for def in found {
            let Some((name, node)) = super::defined_name(def) else { continue };
            if !RESERVED.contains(&name.as_str()) {
                continue;
            }
            cx.report(node, format!("`{name}` is the name of a function of the C library")).emit();
        }
    }
}

const RESERVED: &[&str] = &[
    "memcpy", "memmove", "memset", "memcmp", "memchr", "strcpy", "strncpy", "strcat", "strncat", "strcmp",
    "strncmp", "strlen", "strchr", "strrchr", "strstr", "strdup", "strtok", "strtol", "strtoul", "atoi",
    "atol", "malloc", "calloc", "realloc", "free", "printf", "fprintf", "sprintf", "snprintf", "puts",
    "fputs", "fopen", "fclose", "fread", "fwrite", "exit", "abort", "qsort", "bsearch", "abs", "labs",
    "rand", "srand", "toupper", "tolower", "isalpha", "isdigit", "isspace", "time", "clock", "getenv",
    "system", "remove", "rename", "sqrt", "pow", "floor", "ceil", "fabs", "log", "exp", "sin", "cos",
];
