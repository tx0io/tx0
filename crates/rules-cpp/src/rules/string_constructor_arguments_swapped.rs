use tx0_cpp::kind::{
    ARG_LIST, CHAR_LITERAL, DECLARATION, INIT_DECLARATOR, INITIALIZER_LIST, INT_LITERAL, LITERAL,
};

use crate::cxx::{std_calls, std_type};
use crate::syntax::unparen;
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;

/// The constructor `std::string(count, ch)` takes the count first; `std::string s('x', 3)`
/// makes a string of 120 characters with the value 3, since `'x'` converts to the count.
pub(crate) struct StringConstructorArgumentsSwapped(RuleInfo);

impl StringConstructorArgumentsSwapped {
    pub(crate) fn new() -> Self {
        Self(info(
            "string-constructor-arguments-swapped",
            Tier::Default,
            Level::Error,
            &["bug"],
            "a `std::string` is constructed with a character and then a number, which repeats the number's character instead",
        ))
    }
}

impl Default for StringConstructorArgumentsSwapped {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for StringConstructorArgumentsSwapped {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("string") {
            return;
        }
        let swapped = |args: &[tx0_syntax::SyntaxNode<'_>]| {
            let token = |n: tx0_syntax::SyntaxNode<'_>| {
                let n = unparen(n);
                (n.kind() == LITERAL).then(|| n.first_token().map(tx0_syntax::SyntaxToken::kind)).flatten()
            };
            matches!(args, [a, b] if token(*a) == Some(CHAR_LITERAL) && token(*b) == Some(INT_LITERAL))
        };
        let mut found = Vec::new();
        for (call, _) in std_calls(cx, &["string"]) {
            if call.call.child(ARG_LIST).is_some() && call.arguments().is_some_and(|a| swapped(&a)) {
                found.push(call.call);
            }
        }
        for declaration in cx.nodes_of(DECLARATION) {
            if std_type(cx, declaration.child(tx0_cpp::kind::SPECIFIERS), &["string"]).is_none() {
                continue;
            }
            for init in declaration.children().filter(|c| c.kind() == INIT_DECLARATOR) {
                let Some(list) = init.children().find(|c| c.kind() == ARG_LIST) else { continue };
                let _ = INITIALIZER_LIST;
                if crate::cxx::arguments(list).is_some_and(|a| swapped(&a)) {
                    found.push(list);
                }
            }
        }
        for node in found {
            cx.report(node, "the character comes first and the count second, which the constructor reads the other way round")
                .note("write the count first: `std::string(count, ch)`")
                .emit();
        }
    }
}
