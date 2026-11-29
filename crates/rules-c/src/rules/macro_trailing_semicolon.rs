use tx0_c::kind::{DEFINE_DIRECTIVE, MACRO_BODY, NAME, SEMICOLON};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};

use super::info;

/// `#define RESET(x) (x) = 0;`: the body ends in a semicolon, so `RESET(a);` is two
/// statements, and `if (c) RESET(a); else ...` does not compile because the empty
/// statement ends the `if`. The use supplies the semicolon.
pub(crate) struct MacroTrailingSemicolon(RuleInfo);

impl MacroTrailingSemicolon {
    pub(crate) fn new() -> Self {
        Self(info(
            "macro-trailing-semicolon",
            Tier::Strict,
            Level::Warning,
            &["smell"],
            "the body of a macro ends in a semicolon, which uses add another of their own",
        ))
    }
}

impl Default for MacroTrailingSemicolon {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for MacroTrailingSemicolon {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[DEFINE_DIRECTIVE])
    }

    fn check(&self, cx: &mut Context<'_>) {
        for define in cx.nodes_of(DEFINE_DIRECTIVE) {
            let Some(body) = define.child(MACRO_BODY) else { continue };
            let Some(last) = body.last_token().filter(|t| t.kind() == SEMICOLON) else { continue };
            let name = define
                .child(NAME)
                .map(|n| String::from_utf8_lossy(n.text()).into_owned())
                .unwrap_or_default();
            let range = last.text_range();
            let symbol = crate::symbol(define);
            cx.report_span(
                tx0_diagnostics::Span::new(range.start, range.end),
                symbol,
                format!("the body of `{name}` ends in a semicolon"),
            )
            .note("a use followed by `;` makes an empty statement, which breaks `if` and `else` around it")
            .emit();
        }
    }
}
