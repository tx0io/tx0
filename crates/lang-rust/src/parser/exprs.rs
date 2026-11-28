//! Blocks, statements and expressions.

use tx0_syntax::{SyntaxKind, TokenSet};

use super::paths::{self, Mode};
use super::{Done, P, attrs, items, patterns, types};
use crate::kind::*;

/// Binding power of binary operators, from loosest to tightest.
mod bp {
    pub(super) const ASSIGN: u8 = 1;
    pub(super) const RANGE: u8 = 2;
    pub(super) const OR: u8 = 3;
    pub(super) const AND: u8 = 4;
    pub(super) const COMPARE: u8 = 5;
    pub(super) const BIT_OR: u8 = 6;
    pub(super) const BIT_XOR: u8 = 7;
    pub(super) const BIT_AND: u8 = 8;
    pub(super) const SHIFT: u8 = 9;
    pub(super) const ADD: u8 = 10;
    pub(super) const MUL: u8 = 11;
    pub(super) const CAST: u8 = 12;
}

/// A binary operator at the current position: its binding power and the number of tokens
/// it spans.
#[derive(Clone, Copy)]
struct Operator {
    bp: u8,
    tokens: usize,
}

/// The operator starting at the current token, joining `>` and `=` that touch into shifts,
/// comparisons and compound assignments.
fn operator(p: &P<'_, '_>) -> Option<Operator> {
    let op = |bp, tokens| Some(Operator { bp, tokens });
    match p.current() {
        GT => {
            if p.nth_at(1, GT) && p.joined(1) {
                if p.nth_at(2, EQ) && p.joined(2) { op(bp::ASSIGN, 3) } else { op(bp::SHIFT, 2) }
            } else if p.nth_at(1, EQ) && p.joined(1) {
                op(bp::COMPARE, 2)
            } else {
                op(bp::COMPARE, 1)
            }
        }
        EQ | PLUS_EQ | MINUS_EQ | STAR_EQ | SLASH_EQ | PERCENT_EQ | CARET_EQ | AMP_EQ | PIPE_EQ | SHL_EQ => {
            op(bp::ASSIGN, 1)
        }
        DOT2 | DOT2_EQ => op(bp::RANGE, 1),
        PIPE2 => op(bp::OR, 1),
        AMP2 => op(bp::AND, 1),
        EQ2 | NEQ | LT | LT_EQ => op(bp::COMPARE, 1),
        PIPE => op(bp::BIT_OR, 1),
        CARET => op(bp::BIT_XOR, 1),
        AMP => op(bp::BIT_AND, 1),
        SHL => op(bp::SHIFT, 1),
        PLUS | MINUS => op(bp::ADD, 1),
        STAR | SLASH | PERCENT => op(bp::MUL, 1),
        AS_KW => op(bp::CAST, 1),
        _ => None,
    }
}

/// Tokens that can start an expression.
pub(super) const EXPR_START: TokenSet = paths::SEGMENT.union(LITERALS).union(TokenSet::new(&[
    COLON2,
    LT,
    SHL,
    L_PAREN,
    L_BRACK,
    L_BRACE,
    BANG,
    MINUS,
    STAR,
    AMP,
    AMP2,
    PIPE,
    PIPE2,
    DOT2,
    DOT2_EQ,
    IF_KW,
    MATCH_KW,
    WHILE_KW,
    LOOP_KW,
    FOR_KW,
    RETURN_KW,
    BREAK_KW,
    CONTINUE_KW,
    UNSAFE_KW,
    ASYNC_KW,
    CONST_KW,
    MOVE_KW,
    STATIC_KW,
    LET_KW,
    LIFETIME,
    UNDERSCORE,
    POUND,
]));

pub(super) fn at_expr_start(p: &P<'_, '_>) -> bool {
    p.at_set(EXPR_START)
}

/// An expression.
pub(super) fn expr(p: &mut P<'_, '_>) -> Option<Done> {
    expr_bp(p, bp::ASSIGN, false).map(|(done, _)| done)
}

/// An expression where structs are not allowed: conditions and scrutinees.
fn expr_no_struct(p: &mut P<'_, '_>) -> Option<Done> {
    let saved = p.no_struct;
    p.no_struct = true;
    let done = expr(p);
    p.no_struct = saved;
    done
}

/// An expression whose operators bind at least as tightly as `min`. With `stmt`, a
/// block-like expression at the start ends the expression, as at the start of a
/// statement. Returns the expression and whether it is such a block.
fn expr_bp(p: &mut P<'_, '_>, min: u8, stmt: bool) -> Option<(Done, bool)> {
    if !at_expr_start(p) {
        p.error("expression expected");
        return None;
    }
    if !p.enter() {
        return None;
    }
    let result = expr_bp_inner(p, min, stmt);
    p.leave();
    result
}

fn expr_bp_inner(p: &mut P<'_, '_>, min: u8, stmt: bool) -> Option<(Done, bool)> {
    let (mut lhs, block_like) =
        if p.at(DOT2) || p.at(DOT2_EQ) { (prefix_range(p), false) } else { unary(p, stmt)? };
    if block_like {
        return Some((lhs, true));
    }
    while let Some(op) = operator(p) {
        if op.bp < min {
            break;
        }
        let m = lhs.precede(p);
        if op.bp == bp::CAST {
            p.bump();
            types::type_no_bounds(p);
            lhs = m.complete(p, CAST_EXPR);
            continue;
        }
        if op.bp == bp::RANGE {
            p.bump();
            if at_range_end(p) {
                expr_bp(p, bp::RANGE + 1, false);
            }
            lhs = m.complete(p, RANGE_EXPR);
            continue;
        }
        p.bump_n(op.tokens);
        let kind = if op.bp == bp::ASSIGN {
            expr_bp(p, bp::ASSIGN, false);
            ASSIGN_EXPR
        } else {
            expr_bp(p, op.bp + 1, false);
            BIN_EXPR
        };
        lhs = m.complete(p, kind);
    }
    Some((lhs, false))
}

/// Whether an expression after `..` follows: not when the next token ends the range, as
/// `{` does in a condition.
fn at_range_end(p: &P<'_, '_>) -> bool {
    at_expr_start(p) && !(p.at(L_BRACE) && p.no_struct) && !p.at(POUND)
}

fn prefix_range(p: &mut P<'_, '_>) -> Done {
    let m = p.start();
    p.bump();
    if at_range_end(p) {
        expr_bp(p, bp::RANGE + 1, false);
    }
    m.complete(p, RANGE_EXPR)
}

/// Prefix operators and what they apply to. Returns whether the result is a block-like
/// expression at the start of a statement.
fn unary(p: &mut P<'_, '_>, stmt: bool) -> Option<(Done, bool)> {
    match p.current() {
        MINUS | BANG | STAR => {
            if !p.enter() {
                return None;
            }
            let m = p.start();
            p.bump();
            unary(p, false);
            p.leave();
            Some((m.complete(p, PREFIX_EXPR), false))
        }
        AMP | AMP2 => {
            if !p.enter() {
                return None;
            }
            let m = p.start();
            p.bump();
            if p.at_word(b"raw") && matches!(p.nth(1), CONST_KW | MUT_KW) {
                p.bump_n(2);
            } else {
                p.eat(MUT_KW);
            }
            unary(p, false);
            p.leave();
            Some((m.complete(p, REF_EXPR), false))
        }
        _ => {
            let (atom, block_like) = atom(p, stmt)?;
            Some(postfix(p, atom, block_like && stmt))
        }
    }
}

/// Calls, method calls, field accesses, indexing, `?` and `.await` after an expression. A
/// block at the start of a statement takes only `.` and `?`.
fn postfix(p: &mut P<'_, '_>, mut lhs: Done, mut block_stmt: bool) -> (Done, bool) {
    loop {
        match p.current() {
            QUESTION => {
                let m = lhs.precede(p);
                p.bump();
                lhs = m.complete(p, TRY_EXPR);
            }
            DOT => {
                let m = lhs.precede(p);
                p.bump();
                lhs = match p.current() {
                    AWAIT_KW => {
                        p.bump();
                        m.complete(p, AWAIT_EXPR)
                    }
                    IDENT if p.nth_at(1, L_PAREN) || p.nth_at(1, COLON2) => {
                        p.bump();
                        if p.at(COLON2) {
                            p.bump();
                            if p.at(LT) || p.at(SHL) {
                                paths::generic_args(p);
                            } else {
                                p.error("`<` expected");
                            }
                        }
                        if p.at(L_PAREN) {
                            arg_list(p);
                        } else {
                            p.error("arguments expected");
                        }
                        m.complete(p, METHOD_CALL_EXPR)
                    }
                    IDENT | INT => {
                        p.bump();
                        m.complete(p, FIELD_EXPR)
                    }
                    FLOAT => {
                        // `t.0.1` after a space, as `t. 0.1`, which the lexer cannot split.
                        p.bump();
                        m.complete(p, FIELD_EXPR)
                    }
                    _ => {
                        p.error("field or method name expected");
                        m.complete(p, FIELD_EXPR)
                    }
                };
            }
            L_PAREN if !block_stmt => {
                let m = lhs.precede(p);
                arg_list(p);
                lhs = m.complete(p, CALL_EXPR);
            }
            L_BRACK if !block_stmt => {
                let m = lhs.precede(p);
                p.bump();
                let saved = p.no_struct;
                p.no_struct = false;
                expr(p);
                p.no_struct = saved;
                p.expect(R_BRACK);
                lhs = m.complete(p, INDEX_EXPR);
            }
            _ => return (lhs, block_stmt),
        }
        block_stmt = false;
    }
}

pub(super) fn arg_list(p: &mut P<'_, '_>) {
    let m = p.start();
    p.comma_list(L_PAREN, R_PAREN, |p| {
        attrs::outer_attrs(p);
        expr(p).is_some()
    });
    m.complete(p, ARG_LIST);
}

/// A literal, or a negated number as in patterns and const arguments: `-1`.
pub(super) fn literal_or_negated(p: &mut P<'_, '_>) {
    if p.at(MINUS) {
        let m = p.start();
        p.bump();
        if p.at_set(LITERALS) {
            p.bump_node(LITERAL);
        } else {
            p.error("literal expected");
        }
        m.complete(p, PREFIX_EXPR);
    } else if p.at_set(LITERALS) {
        p.bump_node(LITERAL);
    } else {
        p.error("literal expected");
    }
}

/// Whether a kind is an expression that ends with a block and ends a statement.
fn block_like(kind: SyntaxKind) -> bool {
    matches!(kind, BLOCK | BLOCK_EXPR | IF_EXPR | MATCH_EXPR | WHILE_EXPR | LOOP_EXPR | FOR_EXPR)
}

/// A primary expression. Returns whether it is block-like.
fn atom(p: &mut P<'_, '_>, stmt: bool) -> Option<(Done, bool)> {
    let done = match p.current() {
        INT | FLOAT | CHAR | BYTE | STRING | RAW_STRING | BYTE_STRING | RAW_BYTE_STRING | C_STRING
        | RAW_C_STRING | TRUE_KW | FALSE_KW => p.bump_node(LITERAL),
        L_PAREN => paren_or_tuple(p),
        L_BRACK => array(p),
        L_BRACE => block(p),
        IF_KW => if_expr(p),
        MATCH_KW => match_expr(p),
        FOR_KW if p.nth_at(1, LT) => closure(p),
        WHILE_KW | LOOP_KW | FOR_KW => loop_expr(p, None),
        LIFETIME if p.nth_at(1, COLON) => labeled(p),
        UNSAFE_KW | CONST_KW | ASYNC_KW if p.nth_at(1, L_BRACE) => modified_block(p, 1),
        IDENT if (p.at_word(b"try") || p.at_word(b"gen")) && p.nth_at(1, L_BRACE) => modified_block(p, 1),
        ASYNC_KW if p.nth_at(1, MOVE_KW) && p.nth_at(2, L_BRACE) => modified_block(p, 2),
        IDENT if p.at_word(b"gen") && p.nth_at(1, MOVE_KW) && p.nth_at(2, L_BRACE) => modified_block(p, 2),
        PIPE | PIPE2 | MOVE_KW | ASYNC_KW | STATIC_KW | CONST_KW => closure(p),
        RETURN_KW => jump(p, RETURN_EXPR),
        BREAK_KW => jump(p, BREAK_EXPR),
        CONTINUE_KW => {
            let m = p.start();
            p.bump();
            p.eat(LIFETIME);
            m.complete(p, CONTINUE_EXPR)
        }
        IDENT if p.at_word(b"yield") && !p.nth_at(1, BANG) && !p.nth_at(1, COLON2) => jump(p, YIELD_EXPR),
        IDENT if p.at_word(b"become") && p.nth_at_set(1, EXPR_START) => jump(p, BECOME_EXPR),
        LET_KW => let_expr(p),
        UNDERSCORE => p.bump_node(UNDERSCORE_EXPR),
        POUND if p.nth_at(1, L_BRACK) => {
            // Attributes on an expression belong to the enclosing node.
            attrs::outer_attrs(p);
            return atom(p, stmt);
        }
        _ if paths::at_path_start(p) => path_expr(p),
        _ => {
            p.error("expression expected");
            return None;
        }
    };
    let is_block = block_like(done.kind()) || (done.kind() == MACRO_CALL && p.prev_kind() == R_BRACE);
    Some((done, is_block && stmt))
}

fn path_expr(p: &mut P<'_, '_>) -> Done {
    let single = p.at(IDENT) && p.nth_at(1, BANG);
    let name = if single { Some(p.current_text()) } else { None };
    let path = paths::path(p, Mode::Expr);
    if p.at(BANG) && !p.nth_at(1, EQ) {
        let m = path.precede(p);
        return attrs::macro_call_rest(p, m, name);
    }
    if p.at(L_BRACE) && !p.no_struct {
        let m = path.precede(p);
        record_fields(p);
        return m.complete(p, RECORD_EXPR);
    }
    path.precede(p).complete(p, PATH_EXPR)
}

/// `{ a, b: 1, ..base }` after the path of a struct expression.
fn record_fields(p: &mut P<'_, '_>) {
    let m = p.start();
    p.comma_list(L_BRACE, R_BRACE, |p| {
        if p.at(DOT2) {
            p.bump();
            if !p.at(R_BRACE) {
                expr(p);
            }
            return true;
        }
        let f = p.start();
        attrs::outer_attrs(p);
        if (p.at(IDENT) || p.at(INT)) && p.nth_at(1, COLON) {
            let n = p.start();
            p.bump();
            n.complete(p, NAME);
            p.bump();
            expr(p);
        } else if p.at(IDENT) {
            let path = p.start();
            let inner = p.start();
            p.bump();
            inner.complete(p, PATH);
            path.complete(p, PATH_EXPR);
        } else {
            p.error("field expected");
            f.abandon(p);
            return false;
        }
        f.complete(p, RECORD_EXPR_FIELD);
        true
    });
    m.complete(p, RECORD_EXPR_FIELD_LIST);
}

fn paren_or_tuple(p: &mut P<'_, '_>) -> Done {
    let m = p.start();
    p.bump();
    let saved = p.no_struct;
    p.no_struct = false;
    let mut count = 0;
    let mut trailing = false;
    while !p.at(R_PAREN) && !p.at_list_stop() {
        attrs::outer_attrs(p);
        if expr(p).is_none() {
            break;
        }
        count += 1;
        trailing = p.eat(COMMA);
        if !trailing {
            break;
        }
    }
    p.no_struct = saved;
    if !p.at(R_PAREN) && !p.at_list_stop() {
        p.error_and_skip("`)` expected", TokenSet::EMPTY);
    }
    p.expect(R_PAREN);
    m.complete(p, if count == 1 && !trailing { PAREN_EXPR } else { TUPLE_EXPR })
}

fn array(p: &mut P<'_, '_>) -> Done {
    let m = p.start();
    p.bump();
    let saved = p.no_struct;
    p.no_struct = false;
    if !p.at(R_BRACK) {
        attrs::outer_attrs(p);
        expr(p);
        if p.eat(SEMICOLON) {
            expr(p);
        } else {
            while p.eat(COMMA) {
                if p.at(R_BRACK) || p.at_list_stop() {
                    break;
                }
                attrs::outer_attrs(p);
                if expr(p).is_none() {
                    break;
                }
            }
        }
    }
    p.no_struct = saved;
    if !p.at(R_BRACK) && !p.at_list_stop() {
        p.error_and_skip("`]` expected", TokenSet::EMPTY);
    }
    p.expect(R_BRACK);
    m.complete(p, ARRAY_EXPR)
}

/// A block: `{ statements; tail }`.
pub(super) fn block(p: &mut P<'_, '_>) -> Done {
    let m = p.start();
    if !p.enter() {
        return m.complete(p, BLOCK);
    }
    let saved = p.no_struct;
    p.no_struct = false;
    if p.expect(L_BRACE) {
        attrs::inner_attrs(p);
        statements(p);
        p.expect(R_BRACE);
    }
    p.no_struct = saved;
    p.leave();
    m.complete(p, BLOCK)
}

fn statements(p: &mut P<'_, '_>) {
    while !p.at(R_BRACE) && !p.at_eof() {
        if p.at_item_start() {
            break;
        }
        if p.eat(SEMICOLON) {
            continue;
        }
        let before = p.pos();
        statement(p);
        if p.pos() == before {
            p.error_and_skip("statement expected", TokenSet::new(&[R_BRACE]));
        }
    }
}

fn statement(p: &mut P<'_, '_>) {
    let m = p.start();
    let attributes = attrs::outer_attrs(p);
    if p.at(LET_KW) {
        let_stmt(p);
        m.complete(p, LET_STMT);
        return;
    }
    if items::at_item(p) {
        items::item_after_attrs(p, m, attributes);
        return;
    }
    if !at_expr_start(p) {
        if attributes {
            p.error("statement expected");
            m.complete(p, SyntaxKind::ERROR);
        } else {
            m.abandon(p);
        }
        return;
    }
    let Some((_, block_like)) = expr_bp(p, bp::ASSIGN, true) else {
        m.complete(p, EXPR_STMT);
        return;
    };
    if p.eat(SEMICOLON) {
        m.complete(p, EXPR_STMT);
    } else if p.at(R_BRACE) {
        if attributes {
            m.complete(p, EXPR_STMT);
        } else {
            m.abandon(p);
        }
    } else {
        if !block_like {
            p.error("`;` expected");
        }
        m.complete(p, EXPR_STMT);
    }
}

fn let_stmt(p: &mut P<'_, '_>) {
    p.bump();
    patterns::pattern(p);
    if p.eat(COLON) {
        types::type_(p);
    }
    if p.eat(EQ) {
        expr(p);
        if p.at(ELSE_KW) {
            let e = p.start();
            p.bump();
            block(p);
            e.complete(p, LET_ELSE);
        }
    }
    p.expect(SEMICOLON);
}

/// `let pattern = value` in a condition. The value binds tighter than `&&` and `||`, which
/// join conditions.
fn let_expr(p: &mut P<'_, '_>) -> Done {
    let m = p.start();
    p.bump();
    patterns::pattern(p);
    if p.expect(EQ) {
        expr_bp(p, bp::COMPARE, false);
    }
    m.complete(p, LET_EXPR)
}

fn if_expr(p: &mut P<'_, '_>) -> Done {
    if !p.enter() {
        return p.start().complete(p, IF_EXPR);
    }
    let m = p.start();
    p.bump();
    expr_no_struct(p);
    block(p);
    if p.eat(ELSE_KW) {
        if p.at(IF_KW) {
            // A chain of `else if` nests one level per link; the limit applies.
            if_expr(p);
        } else {
            block(p);
        }
    }
    p.leave();
    m.complete(p, IF_EXPR)
}

fn match_expr(p: &mut P<'_, '_>) -> Done {
    let m = p.start();
    p.bump();
    expr_no_struct(p);
    let arms = p.start();
    let saved = p.no_struct;
    p.no_struct = false;
    if p.expect(L_BRACE) {
        attrs::inner_attrs(p);
        while !p.at(R_BRACE) && !p.at_eof() && !p.at_item_start() {
            let before = p.pos();
            match_arm(p);
            if p.pos() == before {
                p.error_and_skip("match arm expected", TokenSet::new(&[R_BRACE]));
            }
        }
        p.expect(R_BRACE);
    }
    p.no_struct = saved;
    arms.complete(p, MATCH_ARM_LIST);
    m.complete(p, MATCH_EXPR)
}

fn match_arm(p: &mut P<'_, '_>) {
    let m = p.start();
    attrs::outer_attrs(p);
    patterns::pattern(p);
    if p.at(IF_KW) {
        let g = p.start();
        p.bump();
        expr(p);
        g.complete(p, MATCH_GUARD);
    }
    if !p.expect(FAT_ARROW) && !at_expr_start(p) {
        m.complete(p, MATCH_ARM);
        return;
    }
    let body = expr_bp(p, bp::ASSIGN, true);
    let block_like = body.is_some_and(|(_, b)| b);
    if !p.eat(COMMA) && !block_like && !p.at(R_BRACE) {
        p.error("`,` expected");
    }
    m.complete(p, MATCH_ARM);
}

/// `while`, `loop` and `for`, with the label `m` holds, if any.
fn loop_expr(p: &mut P<'_, '_>, m: Option<super::Marker>) -> Done {
    let m = m.unwrap_or_else(|| p.start());
    let kind = match p.current() {
        WHILE_KW => {
            p.bump();
            expr_no_struct(p);
            WHILE_EXPR
        }
        LOOP_KW => {
            p.bump();
            LOOP_EXPR
        }
        _ => {
            p.bump();
            patterns::pattern(p);
            p.expect(IN_KW);
            expr_no_struct(p);
            FOR_EXPR
        }
    };
    block(p);
    m.complete(p, kind)
}

/// `'label: loop {}` and `'label: {}`.
fn labeled(p: &mut P<'_, '_>) -> Done {
    let m = p.start();
    let l = p.start();
    p.bump_n(2);
    l.complete(p, LABEL);
    match p.current() {
        WHILE_KW | LOOP_KW | FOR_KW => loop_expr(p, Some(m)),
        L_BRACE => {
            block(p);
            m.complete(p, BLOCK_EXPR)
        }
        _ => {
            p.error("loop or block expected");
            m.complete(p, BLOCK_EXPR)
        }
    }
}

/// `unsafe {}`, `async move {}`, `const {}`, `try {}`: `modifiers` tokens, then a block.
fn modified_block(p: &mut P<'_, '_>, modifiers: usize) -> Done {
    let m = p.start();
    p.bump_n(modifiers);
    block(p);
    m.complete(p, BLOCK_EXPR)
}

fn closure(p: &mut P<'_, '_>) -> Done {
    let m = p.start();
    if p.at(FOR_KW) {
        types::for_binder(p);
    }
    while matches!(p.current(), CONST_KW | STATIC_KW | ASYNC_KW | MOVE_KW) {
        p.bump();
    }
    if p.at(PIPE) {
        let params = p.start();
        p.bump();
        while !p.at(PIPE) && !p.at_list_stop() {
            let param = p.start();
            attrs::outer_attrs(p);
            patterns::pattern_single(p);
            if p.eat(COLON) {
                types::type_no_bounds(p);
            }
            param.complete(p, PARAM);
            if !p.eat(COMMA) {
                break;
            }
        }
        p.expect(PIPE);
        params.complete(p, CLOSURE_PARAMS);
    } else if !p.eat(PIPE2) {
        p.error("closure parameters expected");
    }
    if p.at(THIN_ARROW) {
        types::ret_type(p);
        if p.at(L_BRACE) {
            block(p);
        } else {
            p.error("a closure with a return type needs a block");
        }
    } else {
        expr(p);
    }
    m.complete(p, CLOSURE_EXPR)
}

/// `return`, `break 'label`, `yield` and `become`, with an optional value.
fn jump(p: &mut P<'_, '_>, kind: SyntaxKind) -> Done {
    let m = p.start();
    p.bump();
    if kind == BREAK_EXPR {
        p.eat(LIFETIME);
    }
    if at_expr_start(p) && !(p.at(L_BRACE) && p.no_struct) && !p.at(POUND) {
        expr(p);
    }
    m.complete(p, kind)
}
