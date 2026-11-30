//! The HCL grammar: bodies of attributes and blocks, and expressions by precedence
//! climbing. Line breaks end attributes and separate object items; inside parentheses,
//! brackets and the braces of expressions they are skipped.

use tx0_syntax::{CompletedMarker, Parser, SyntaxKind, TokenSet};

use crate::kind::*;

/// Nesting deeper than this is an error, so that no input can exhaust the stack.
const MAX_DEPTH: u32 = 256;

pub(crate) fn config_file(p: &mut Parser<'_>) {
    body(p, false);
}

/// Attributes and blocks up to the end of the file, or up to `}` inside a block.
fn body(p: &mut Parser<'_>, in_block: bool) {
    loop {
        while p.eat(NEWLINE) {}
        if p.at_eof() || (in_block && p.at(R_BRACE)) {
            return;
        }
        // A quoted name, as in `"default" = {...}`, is HCL 1, which configurations read
        // by HCL 1 parsers, as Vault's are, still use.
        if p.at(STRING) && p.nth_at(1, EQ) {
            attribute(p);
        } else if p.at(IDENT) {
            if p.nth_at(1, EQ) {
                attribute(p);
            } else {
                block(p);
            }
        } else {
            let m = p.start();
            p.error("expected an attribute or a block");
            while !p.at_eof() && !p.at(NEWLINE) && (!in_block || !p.at(R_BRACE)) {
                p.bump();
            }
            m.complete(p, SyntaxKind::ERROR);
        }
    }
}

fn end_of_line(p: &mut Parser<'_>) {
    if p.at(NEWLINE) || p.at_eof() || p.at(R_BRACE) {
        p.eat(NEWLINE);
        return;
    }
    let m = p.start();
    p.error("expected the end of the line");
    while !p.at_eof() && !p.at(NEWLINE) && !p.at(R_BRACE) {
        p.bump();
    }
    m.complete(p, SyntaxKind::ERROR);
    p.eat(NEWLINE);
}

fn attribute(p: &mut Parser<'_>) {
    let m = p.start();
    p.bump();
    p.bump();
    if !expression(p, false) {
        p.error("expected an expression");
    }
    end_of_line(p);
    m.complete(p, ATTRIBUTE);
}

fn block(p: &mut Parser<'_>) {
    let m = p.start();
    p.bump();
    while p.at(STRING) || p.at(IDENT) {
        p.bump();
    }
    if !p.eat(L_BRACE) {
        p.error("expected `{` or `=`");
        while !p.at_eof() && !p.at(NEWLINE) {
            p.bump();
        }
        m.complete(p, BLOCK);
        return;
    }
    if p.enter(MAX_DEPTH) {
        body(p, true);
        p.leave();
    } else {
        p.error("nesting too deep");
        while !p.at_eof() && !p.at(R_BRACE) {
            p.bump();
        }
    }
    if !p.eat(R_BRACE) {
        p.error("expected `}`");
    }
    end_of_line(p);
    m.complete(p, BLOCK);
}

fn skip_newlines(p: &mut Parser<'_>, nested: bool) {
    if nested {
        while p.eat(NEWLINE) {}
    }
}

/// Parses an expression; `nested` says line breaks inside it are insignificant. Returns
/// whether there was one.
fn expression(p: &mut Parser<'_>, nested: bool) -> bool {
    if !p.enter(MAX_DEPTH) {
        p.error("nesting too deep");
        let m = p.start();
        p.bump();
        m.complete(p, SyntaxKind::ERROR);
        return true;
    }
    let found = conditional(p, nested);
    p.leave();
    found
}

fn conditional(p: &mut Parser<'_>, nested: bool) -> bool {
    let Some(condition) = binary(p, 0, nested) else { return false };
    // Line breaks before `?` are skipped inside brackets; others end the item.
    let mut ahead = 0;
    while nested && p.nth_at(ahead, NEWLINE) {
        ahead += 1;
    }
    if p.nth_at(ahead, QUESTION) {
        skip_newlines(p, nested);
    }
    if p.at(QUESTION) {
        let m = condition.precede(p);
        p.bump();
        skip_newlines(p, nested);
        if !expression(p, nested) {
            p.error("expected an expression");
        }
        skip_newlines(p, nested);
        if p.eat(COLON) {
            skip_newlines(p, nested);
            if !expression(p, nested) {
                p.error("expected an expression");
            }
        } else {
            p.error("expected `:`");
        }
        m.complete(p, CONDITIONAL);
    }
    true
}

fn precedence(kind: SyntaxKind) -> Option<u8> {
    Some(match kind {
        OR => 1,
        AND => 2,
        EQ2 | NEQ => 3,
        LT | GT | LTE | GTE => 4,
        PLUS | MINUS => 5,
        STAR | SLASH | PERCENT => 6,
        _ => return None,
    })
}

fn binary(p: &mut Parser<'_>, min: u8, nested: bool) -> Option<CompletedMarker> {
    let mut left = unary(p, nested)?;
    loop {
        if nested {
            // An operator may start the next line only inside brackets.
            let mut ahead = 0;
            while p.nth_at(ahead, NEWLINE) {
                ahead += 1;
            }
            if precedence(p.nth(ahead)).is_none_or(|prec| prec <= min) {
                break;
            }
            skip_newlines(p, true);
        }
        let Some(prec) = precedence(p.current()) else { break };
        if prec <= min {
            break;
        }
        let m = left.precede(p);
        p.bump();
        skip_newlines(p, nested);
        if binary(p, prec, nested).is_none() {
            p.error("expected an operand");
        }
        left = m.complete(p, BINARY);
    }
    Some(left)
}

fn unary(p: &mut Parser<'_>, nested: bool) -> Option<CompletedMarker> {
    if p.at(BANG) || p.at(MINUS) {
        let m = p.start();
        p.bump();
        if !p.enter(MAX_DEPTH) {
            p.error("nesting too deep");
            return Some(m.complete(p, UNARY));
        }
        if unary(p, nested).is_none() {
            p.error("expected an operand");
        }
        p.leave();
        return Some(m.complete(p, UNARY));
    }
    postfix(p, nested)
}

fn postfix(p: &mut Parser<'_>, nested: bool) -> Option<CompletedMarker> {
    let mut expr = primary(p)?;
    loop {
        if p.at(DOT) {
            let m = expr.precede(p);
            p.bump();
            let kind = if p.eat(STAR) {
                SPLAT
            } else {
                if !p.eat(IDENT) && !p.eat(NUMBER) {
                    p.error("expected an attribute name");
                }
                GET_ATTR
            };
            expr = m.complete(p, kind);
        } else if p.at(L_BRACK) {
            let m = expr.precede(p);
            p.bump();
            skip_newlines(p, true);
            let kind = if p.eat(STAR) {
                SPLAT
            } else {
                if !expression(p, true) {
                    p.error("expected an index");
                }
                INDEX
            };
            skip_newlines(p, true);
            if !p.eat(R_BRACK) {
                p.error("expected `]`");
            }
            expr = m.complete(p, kind);
        } else {
            break;
        }
    }
    let _ = nested;
    Some(expr)
}

fn primary(p: &mut Parser<'_>) -> Option<CompletedMarker> {
    let m = p.start();
    let kind = match p.current() {
        NUMBER => {
            p.bump();
            LITERAL
        }
        STRING => {
            p.bump();
            TEMPLATE
        }
        HEREDOC => {
            p.bump();
            HEREDOC_EXPR
        }
        IDENT => {
            let text = p.current_text();
            let literal = matches!(text, b"true" | b"false" | b"null");
            p.bump();
            // Namespaced functions: `provider::aws::arn_parse(...)`.
            while p.at(COLON) && p.nth_at(1, COLON) && p.nth_at(2, IDENT) {
                p.bump();
                p.bump();
                p.bump();
            }
            if !literal && p.at(L_PAREN) {
                arguments(p);
                FUNCTION_CALL
            } else if literal {
                LITERAL
            } else {
                VARIABLE
            }
        }
        L_PAREN => {
            p.bump();
            skip_newlines(p, true);
            if !expression(p, true) {
                p.error("expected an expression");
            }
            skip_newlines(p, true);
            if !p.eat(R_PAREN) {
                p.error("expected `)`");
            }
            PAREN
        }
        L_BRACK => collection(p, R_BRACK),
        L_BRACE => collection(p, R_BRACE),
        _ => {
            m.abandon(p);
            return None;
        }
    };
    Some(m.complete(p, kind))
}

fn arguments(p: &mut Parser<'_>) {
    let m = p.start();
    p.bump();
    loop {
        skip_newlines(p, true);
        if p.at(R_PAREN) || p.at_eof() {
            break;
        }
        if !expression(p, true) {
            p.error_and_bump("expected an argument", TokenSet::new(&[R_PAREN]));
            continue;
        }
        skip_newlines(p, true);
        p.eat(ELLIPSIS);
        skip_newlines(p, true);
        if !p.eat(COMMA) {
            break;
        }
    }
    skip_newlines(p, true);
    if !p.eat(R_PAREN) {
        p.error("expected `)`");
    }
    m.complete(p, ARG_LIST);
}

/// A tuple, an object or a for expression, from its opening bracket or brace.
fn collection(p: &mut Parser<'_>, close: SyntaxKind) -> SyntaxKind {
    p.bump();
    skip_newlines(p, true);
    if p.at(IDENT) && p.current_text() == b"for" && !p.nth_at(1, EQ) && !p.nth_at(1, COLON) {
        for_expression(p, close);
        return FOR_EXPR;
    }
    let object = close == R_BRACE;
    loop {
        skip_newlines(p, true);
        if p.at(close) || p.at_eof() {
            break;
        }
        let start = p.position();
        if object {
            let item = p.start();
            if !expression(p, true) {
                item.abandon(p);
                p.error_and_bump("expected an object item", TokenSet::new(&[close]));
                continue;
            }
            skip_newlines(p, true);
            if p.eat(EQ) || p.eat(COLON) {
                skip_newlines(p, true);
                if !expression(p, true) {
                    p.error("expected a value");
                }
            } else {
                p.error("expected `=` or `:`");
            }
            item.complete(p, OBJECT_ITEM);
        } else if !expression(p, true) {
            p.error_and_bump("expected an element", TokenSet::new(&[close]));
            continue;
        }
        // Items are separated by commas or, in objects, line breaks.
        let newline = p.at(NEWLINE);
        skip_newlines(p, true);
        if !p.eat(COMMA) && (!object || !newline) && !p.at(close) {
            if p.position() == start {
                p.error_and_bump("expected `,`", TokenSet::new(&[close]));
            } else {
                p.error("expected `,`");
                if !p.at(close) && !p.at(IDENT) && !p.at(STRING) {
                    break;
                }
            }
        }
    }
    if !p.eat(close) {
        p.error(if object { "expected `}`" } else { "expected `]`" });
    }
    if object { OBJECT } else { TUPLE }
}

fn for_expression(p: &mut Parser<'_>, close: SyntaxKind) {
    p.bump();
    p.expect(IDENT);
    if p.eat(COMMA) {
        p.expect(IDENT);
    }
    if p.at(IDENT) && p.current_text() == b"in" {
        p.bump();
    } else {
        p.error("expected `in`");
    }
    skip_newlines(p, true);
    expression(p, true);
    skip_newlines(p, true);
    p.expect(COLON);
    skip_newlines(p, true);
    expression(p, true);
    skip_newlines(p, true);
    if close == R_BRACE && p.eat(ARROW) {
        skip_newlines(p, true);
        expression(p, true);
        skip_newlines(p, true);
        p.eat(ELLIPSIS);
    }
    skip_newlines(p, true);
    if p.at(IDENT) && p.current_text() == b"if" {
        p.bump();
        skip_newlines(p, true);
        expression(p, true);
    }
    skip_newlines(p, true);
    while !p.at_eof() && !p.at(close) {
        p.error_and_bump("unexpected token in the for expression", TokenSet::new(&[close]));
    }
    if !p.eat(close) {
        p.error("expected the end of the for expression");
    }
}
