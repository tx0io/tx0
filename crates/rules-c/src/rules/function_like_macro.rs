use tx0_c::kind::{ARROW, DEFINE_DIRECTIVE, DOT, HASH, HASH2, IDENT, L_BRACE, SEMICOLON};
use tx0_c::kind::{KEYWORDS, TYPE_KEYWORDS};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use crate::directives::Define;

/// `#define SQUARE(x) ((x) * (x))`: a macro evaluates its arguments as often as they
/// occur, has no type checking and cannot be stepped into; a `static inline` function
/// does the same job safely.
///
/// Only macros whose body is a plain expression count: macros that paste or quote tokens,
/// take a variable number of arguments, contain statements or keywords of types, or use
/// a parameter as a type or a member name, need to be macros.
pub(crate) struct FunctionLikeMacro(RuleInfo);

impl FunctionLikeMacro {
    pub(crate) fn new() -> Self {
        Self(info(
            "function-like-macro",
            Tier::Strict,
            Level::Warning,
            &["maintainability"],
            "a function-like macro computes a value that a function could compute",
        ))
    }
}

impl Default for FunctionLikeMacro {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for FunctionLikeMacro {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let found: Vec<_> =
            cx.nodes_of(DEFINE_DIRECTIVE).filter_map(Define::of).filter(|d| d.params.is_some()).collect();
        for define in found {
            let body = define.body_tokens();
            let params = define.param_names();
            if body.is_empty()
                || params.is_empty()
                || define.params.is_some_and(|p| p.text().windows(3).any(|w| w == b"..."))
            {
                continue;
            }
            let special = body.iter().any(|t| {
                [HASH, HASH2, L_BRACE, SEMICOLON].contains(&t.kind())
                    || KEYWORDS.contains(t.kind())
                    || TYPE_KEYWORDS.contains(t.kind())
                    || t.text().starts_with(b"__")
            });
            // A parameter after `.` or `->`, or right before another name, stands for a member or a type.
            let structural = body.windows(2).any(|w| {
                let param = |t: &tx0_syntax::SyntaxToken<'_>| {
                    t.kind() == IDENT && params.iter().any(|p| p.text() == t.text())
                };
                ((w[0].kind() == DOT || w[0].kind() == ARROW) && param(&w[1]))
                    || (param(&w[0]) && w[1].kind() == IDENT)
            });
            if special || structural {
                continue;
            }
            let name = crate::facts::name_of(define.name);
            cx.report(define.node, format!("`{name}` could be a function")).emit();
        }
    }
}
