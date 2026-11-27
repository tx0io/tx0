//! Directive nodes, from the tokens the lexer flagged as belonging to a directive.
//!
//! The grammar never sees these tokens; [`P::flush`] calls [`directive`] for each
//! directive before the next grammar token. A directive's tokens run from its `#` to the
//! last token on its line, so this works on the tree's tokens directly.

use tx0_syntax::SyntaxKind;

use super::P;
use crate::kind::*;
use crate::lexer::{DIRECTIVE, DIRECTIVE_START, JOINED};

/// Parses the directive whose `#` is the current token of the tree.
pub(super) fn directive(p: &mut P<'_, '_>) {
    let m = p.inner.start();
    p.inner.bump();
    if !in_directive(p) {
        m.complete(p.inner, NULL_DIRECTIVE);
        return;
    }
    let name = p.inner.current();
    let kind = match (name, p.inner.current_text()) {
        (IF_KW, _) => IF_DIRECTIVE,
        (ELSE_KW, _) => ELSE_DIRECTIVE,
        (IDENT, b"include" | b"include_next" | b"import") => INCLUDE_DIRECTIVE,
        (IDENT, b"embed") => EMBED_DIRECTIVE,
        (IDENT, b"define") => DEFINE_DIRECTIVE,
        (IDENT, b"undef") => UNDEF_DIRECTIVE,
        (IDENT, b"ifdef") => IFDEF_DIRECTIVE,
        (IDENT, b"ifndef") => IFNDEF_DIRECTIVE,
        (IDENT, b"elif") => ELIF_DIRECTIVE,
        (IDENT, b"elifdef") => ELIFDEF_DIRECTIVE,
        (IDENT, b"elifndef") => ELIFNDEF_DIRECTIVE,
        (IDENT, b"endif") => ENDIF_DIRECTIVE,
        (IDENT, b"line") | (INT_LITERAL, _) => LINE_DIRECTIVE,
        (IDENT, b"error") => ERROR_DIRECTIVE,
        (IDENT, b"warning") => WARNING_DIRECTIVE,
        (IDENT, b"pragma") => PRAGMA_DIRECTIVE,
        _ => OTHER_DIRECTIVE,
    };
    if kind != LINE_DIRECTIVE || name != INT_LITERAL {
        p.inner.bump();
    }
    match kind {
        INCLUDE_DIRECTIVE | EMBED_DIRECTIVE => {
            if in_directive(p) && matches!(p.inner.current(), HEADER_NAME | STRING_LITERAL) {
                p.inner.bump();
            }
        }
        DEFINE_DIRECTIVE => {
            if in_directive(p) && is_name(p.inner.current()) {
                bump_name(p);
                if in_directive(p) && p.inner.at(L_PAREN) && joined(p) {
                    macro_params(p);
                }
            }
            rest(p, MACRO_BODY);
        }
        UNDEF_DIRECTIVE | IFDEF_DIRECTIVE | IFNDEF_DIRECTIVE | ELIFDEF_DIRECTIVE | ELIFNDEF_DIRECTIVE
            if in_directive(p) && is_name(p.inner.current()) =>
        {
            bump_name(p);
        }
        _ => {}
    }
    rest(p, DIRECTIVE_TOKENS);
    m.complete(p.inner, kind);
}

/// Whether the current token of the tree continues the directive being parsed.
fn in_directive(p: &P<'_, '_>) -> bool {
    let flags = p.tokens.flags.get(p.inner.position()).copied().unwrap_or(0);
    flags & DIRECTIVE != 0 && flags & DIRECTIVE_START == 0
}

fn joined(p: &P<'_, '_>) -> bool {
    p.tokens.flags.get(p.inner.position()).is_some_and(|flags| flags & JOINED != 0)
}

/// Identifiers and keywords can both be macro names.
fn is_name(kind: SyntaxKind) -> bool {
    kind == IDENT || KEYWORDS.contains(kind)
}

fn bump_name(p: &mut P<'_, '_>) {
    let m = p.inner.start();
    p.inner.bump();
    m.complete(p.inner, NAME);
}

/// The parameters of a function-like macro, up to the `)` or the end of the line.
fn macro_params(p: &mut P<'_, '_>) {
    let m = p.inner.start();
    p.inner.bump();
    while in_directive(p) {
        let close = p.inner.at(R_PAREN);
        p.inner.bump();
        if close {
            break;
        }
    }
    m.complete(p.inner, MACRO_PARAMS);
}

/// The remaining tokens of the directive, if any, in a node of `kind`.
fn rest(p: &mut P<'_, '_>, kind: SyntaxKind) {
    if !in_directive(p) {
        return;
    }
    let m = p.inner.start();
    while in_directive(p) {
        p.inner.bump();
    }
    m.complete(p.inner, kind);
}
