use tx0_cpp::kind::{DECLARATION, EQ, INIT_DECLARATOR, INT_KW, LONG_KW, NAME, SHORT_KW, UNSIGNED_KW};

use crate::cxx::{MemberCall, string_variable};
use crate::scope::Scopes;
use crate::syntax::unparen;
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;

/// `find` returns a `size_t`, and `std::string::npos` is its largest value; stored in an `int`
/// it becomes `-1` by an implementation-defined conversion, and comparisons with `npos` no
/// longer match. `size_t` or `auto` keep the value.
pub(crate) struct StringPositionInInt(RuleInfo);

impl StringPositionInInt {
    pub(crate) fn new() -> Self {
        Self(info(
            "string-position-in-int",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "the result of a string's `find` is stored in an `int` or `unsigned`, which cannot hold `npos` and truncates large positions",
        ))
    }
}

impl Default for StringPositionInInt {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for StringPositionInInt {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("find") {
            return;
        }
        let scopes = Scopes::of(cx);
        for declaration in cx.nodes_of(DECLARATION) {
            let Some(specifiers) = declaration.child(tx0_cpp::kind::SPECIFIERS) else { continue };
            let kinds: Vec<_> = specifiers
                .child_tokens()
                .map(tx0_syntax::SyntaxToken::kind)
                .filter(|k| *k != tx0_cpp::kind::CONST_KW)
                .collect();
            let narrow = specifiers.children().next().is_none()
                && !kinds.is_empty()
                && kinds.iter().all(|k| [INT_KW, UNSIGNED_KW, SHORT_KW].contains(k))
                && !kinds.contains(&LONG_KW);
            if !narrow {
                continue;
            }
            for init in declaration.children().filter(|c| c.kind() == INIT_DECLARATOR) {
                if init.first_child().is_none_or(|d| d.kind() != NAME) || init.child_token(EQ).is_none() {
                    continue;
                }
                let Some(call) = init.children().last().and_then(|v| MemberCall::of(unparen(v))) else {
                    continue;
                };
                if !matches!(
                    call.name,
                    b"find"
                        | b"rfind"
                        | b"find_first_of"
                        | b"find_last_of"
                        | b"find_first_not_of"
                        | b"find_last_not_of"
                ) || !string_variable(cx, &scopes, call.object)
                {
                    continue;
                }
                cx.report(init, "the position from `find` is narrowed to a type that cannot hold `npos`")
                    .note("declare the variable `std::size_t` or `auto`")
                    .emit();
            }
        }
    }
}
