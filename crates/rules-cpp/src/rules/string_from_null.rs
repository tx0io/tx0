use tx0_cpp::kind::{ARG_LIST, DECLARATION, EQ, INIT_DECLARATOR, INITIALIZER_LIST, LITERAL, NAME, NAME_REF};

use crate::cxx::std_type;
use crate::syntax::unparen;
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;

/// The constructor of `std::string` from a `const char *` reads the characters it points to;
/// given a null pointer it reads address zero. C++23 deletes the constructor from `nullptr`,
/// but `0` and `NULL` still compile.
pub(crate) struct StringFromNull(RuleInfo);

impl StringFromNull {
    pub(crate) fn new() -> Self {
        Self(info(
            "string-from-null",
            Tier::Default,
            Level::Error,
            &["bug", "cwe-476"],
            "a `std::string` is constructed from `0`, `NULL` or `nullptr`, which is undefined behaviour",
        ))
    }
}

impl Default for StringFromNull {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for StringFromNull {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let null = |n: tx0_syntax::SyntaxNode<'_>| {
            let n = unparen(n);
            (n.kind() == LITERAL && matches!(n.text(), b"0" | b"nullptr"))
                || (n.kind() == NAME_REF && n.text() == b"NULL")
        };
        for declaration in cx.nodes_of(DECLARATION) {
            if std_type(cx, declaration.child(tx0_cpp::kind::SPECIFIERS), &["string", "wstring"]).is_none() {
                continue;
            }
            for init in declaration.children().filter(|c| c.kind() == INIT_DECLARATOR) {
                if init.first_child().is_none_or(|d| d.kind() != NAME) {
                    continue;
                }
                let value = if init.child_token(EQ).is_some() {
                    init.children().last()
                } else {
                    init.children().find(|c| c.kind() == ARG_LIST || c.kind() == INITIALIZER_LIST).and_then(
                        |l| {
                            let args: Vec<_> = l.children().collect();
                            (args.len() == 1).then(|| args[0])
                        },
                    )
                };
                let Some(value) = value.filter(|v| null(*v)) else { continue };
                cx.report(value, "the string is constructed from a null pointer")
                    .note("leave the string empty with `std::string s;`")
                    .emit();
            }
        }
    }
}
