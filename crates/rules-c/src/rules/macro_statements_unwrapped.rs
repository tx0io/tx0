use tx0_c::kind::{
    DEFINE_DIRECTIVE, DO_KW, FOR_KW, IF_KW, L_BRACE, L_BRACK, L_PAREN, MACRO_BODY, MACRO_PARAMS, NAME,
    R_BRACE, R_BRACK, R_PAREN, SEMICOLON, SWITCH_KW, WHILE_KW,
};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxToken;

use super::info;

/// `#define SWAP(a, b) t = a; a = b; b = t`: a macro made of several statements is not one
/// statement where it is used, so in `if (x > y) SWAP(x, y);` only the first statement
/// depends on the condition. Wrapping the body in `do { ... } while (0)` makes it one.
///
/// The body of a macro with parameters must hold a semicolon outside parentheses and
/// braces with more tokens after it, and not start with a keyword that makes it one
/// statement, as `do`, `if`, a loop or a brace does. Bodies that start like declarations,
/// which are meant for the top level, are left alone.
pub(crate) struct MacroStatementsUnwrapped(RuleInfo);

impl MacroStatementsUnwrapped {
    pub(crate) fn new() -> Self {
        Self(info(
            "macro-statements-unwrapped",
            Tier::Strict,
            Level::Warning,
            &["bug"],
            "a macro expands to several statements that are not wrapped into one",
        ))
    }
}

impl Default for MacroStatementsUnwrapped {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for MacroStatementsUnwrapped {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[DEFINE_DIRECTIVE])
    }

    fn check(&self, cx: &mut Context<'_>) {
        for define in cx.nodes_of(DEFINE_DIRECTIVE) {
            if define.child(MACRO_PARAMS).is_none() {
                continue;
            }
            let Some(body) = define.child(MACRO_BODY) else { continue };
            let tokens: Vec<SyntaxToken<'_>> = body.tokens().collect();
            let Some(first) = tokens.first() else { continue };
            if [DO_KW, IF_KW, FOR_KW, WHILE_KW, SWITCH_KW, L_BRACE].contains(&first.kind())
                || declaration_start(first)
            {
                continue;
            }
            if !separates_statements(&tokens) {
                continue;
            }
            let name = define
                .child(NAME)
                .map(|n| String::from_utf8_lossy(n.text()).into_owned())
                .unwrap_or_default();
            cx.report(body, format!("`{name}` expands to several statements"))
                .note("after `if` or a loop without braces only the first one is conditional; wrap the body in `do { ... } while (0)`")
                .emit();
        }
    }
}

/// Whether a semicolon at the outermost level is followed by more tokens.
fn separates_statements(tokens: &[SyntaxToken<'_>]) -> bool {
    let mut depth = 0i32;
    for (i, token) in tokens.iter().enumerate() {
        let kind = token.kind();
        if [L_PAREN, L_BRACE, L_BRACK].contains(&kind) {
            depth += 1;
        } else if [R_PAREN, R_BRACE, R_BRACK].contains(&kind) {
            depth -= 1;
        } else if kind == SEMICOLON && depth == 0 && i + 1 < tokens.len() {
            return true;
        }
    }
    false
}

/// Whether a body starts as a declaration does: with a storage class, a type keyword, or
/// `struct`, `union`, `enum` or `typedef`.
fn declaration_start(token: &SyntaxToken<'_>) -> bool {
    let kind = token.kind();
    tx0_c::kind::STORAGE.contains(kind)
        || tx0_c::kind::TYPE_KEYWORDS.contains(kind)
        || tx0_c::kind::QUALIFIERS.contains(kind)
        || [tx0_c::kind::STRUCT_KW, tx0_c::kind::UNION_KW, tx0_c::kind::ENUM_KW].contains(&kind)
}
