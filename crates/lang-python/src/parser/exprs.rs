//! Expressions, and the rules for what may be assigned to.
//!
//! The functions follow the levels of the Python grammar, from `star_expressions` down
//! to atoms. Binary operators are parsed by precedence climbing over the levels from `or`
//! to `*`. Each parsed expression carries a [`Target`], computed on the way up, which
//! says whether it could be assigned or deleted; statements check it once they see an
//! `=` or a `del`.

use tx0_syntax::{CompletedMarker, Parser, SyntaxKind, TokenSet};

use super::{LINE_END, enter, error_bump, signatures, skip_balanced};
use crate::kind::*;

/// A parsed expression, and what it could stand for as a target.
#[derive(Clone, Copy, Debug)]
pub(super) struct Expr {
    pub(super) marker: CompletedMarker,
    target: Target,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Target {
    /// A name, attribute or subscript, possibly in parentheses.
    Single,
    /// A tuple or list of targets; `starred` if a starred target is in it, at any depth.
    Sequence { starred: bool },
    /// A starred target, `*a`.
    Starred,
    /// Anything else, with the kind of the node that cannot be a target.
    Invalid(SyntaxKind),
}

impl Target {
    /// The target of a tuple or list after adding one more element.
    fn add(self, element: Self) -> Self {
        match (self, element) {
            (Self::Invalid(kind), _) | (_, Self::Invalid(kind)) => Self::Invalid(kind),
            (Self::Sequence { .. }, Self::Starred) => Self::Sequence { starred: true },
            (Self::Sequence { starred }, Self::Sequence { starred: inner }) => {
                Self::Sequence { starred: starred || inner }
            }
            (sequence, _) => sequence,
        }
    }
}

impl Expr {
    fn new(marker: CompletedMarker) -> Self {
        Self { marker, target: Target::Invalid(marker.kind()) }
    }

    fn kind(self) -> SyntaxKind {
        self.marker.kind()
    }
}

/// What a target is used for. Each use allows different targets.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Use {
    /// `=`, `for`, `with ... as` and comprehensions: names, attributes, subscripts, and
    /// tuples and lists of them, with starred elements.
    Assign,
    /// `del`: the same without starred elements.
    Delete,
    /// Augmented assignment: a single name, attribute or subscript.
    Augment,
    /// An annotated assignment: the same.
    Annotate,
}

/// Reports an error at the current token if `expr` cannot be used as a target in this way.
pub(super) fn check_target(p: &mut Parser<'_>, expr: Expr, usage: Use) {
    let allowed = match usage {
        Use::Assign => matches!(expr.target, Target::Single | Target::Sequence { .. } | Target::Starred),
        Use::Delete => matches!(expr.target, Target::Single | Target::Sequence { starred: false }),
        Use::Augment | Use::Annotate => expr.target == Target::Single,
    };
    if allowed {
        return;
    }
    let offending = if let Target::Invalid(kind) = expr.target { kind } else { expr.kind() };
    let what = crate::PYTHON.describe(offending);
    let message = match (usage, expr.target) {
        (Use::Assign, _) => format!("cannot assign to {what}"),
        (Use::Delete, Target::Invalid(_)) => format!("cannot delete {what}"),
        (Use::Delete, _) => "cannot delete starred".to_owned(),
        (Use::Augment, _) => format!("{what} is an illegal expression for augmented assignment"),
        (Use::Annotate, Target::Sequence { .. }) => {
            format!("only single target (not {what}) can be annotated")
        }
        (Use::Annotate, _) => "illegal target for annotation".to_owned(),
    };
    p.error(message);
}

/// Whether an expression, or a starred expression, can start at the current token.
pub(super) fn at_expr_start(p: &Parser<'_>) -> bool {
    const START: TokenSet = TokenSet::new(&[
        IDENT,
        INT,
        FLOAT,
        IMAG,
        STRING,
        FSTRING_START,
        TSTRING_START,
        NONE_KW,
        TRUE_KW,
        FALSE_KW,
        ELLIPSIS,
        L_PAREN,
        L_BRACK,
        L_BRACE,
        MINUS,
        PLUS,
        TILDE,
        NOT_KW,
        AWAIT_KW,
        LAMBDA_KW,
        STAR,
        SyntaxKind::UNKNOWN,
    ]);
    p.at_set(START)
}

fn at_comprehension(p: &Parser<'_>) -> bool {
    p.at(FOR_KW) || p.at(ASYNC_KW) && p.nth_at(1, FOR_KW)
}

/// A yield expression or expressions, as on the right of an assignment.
pub(super) fn rhs(p: &mut Parser<'_>) -> Option<Expr> {
    if p.at(YIELD_KW) { Some(yield_expr(p)) } else { star_expressions(p) }
}

/// `'yield' ['from' Expr | Exprs]`
fn yield_expr(p: &mut Parser<'_>) -> Expr {
    let m = p.start();
    p.bump();
    if p.eat(FROM_KW) {
        expression(p);
    } else if at_expr_start(p) {
        star_expressions(p);
    }
    Expr::new(m.complete(p, YIELD_EXPR))
}

/// Expressions and starred expressions separated by commas; a tuple if there is a comma.
pub(super) fn star_expressions(p: &mut Parser<'_>) -> Option<Expr> {
    tuple(p, star_expression)
}

/// `'*' bitwise_or`, or an expression.
pub(super) fn star_expression(p: &mut Parser<'_>) -> Option<Expr> {
    if p.at(STAR) { Some(starred(p, bitwise_or)) } else { expression(p) }
}

/// The subject of a match statement.
pub(super) fn subject(p: &mut Parser<'_>) {
    if let Some(subject) = tuple(p, star_named_expr)
        && subject.kind() == STARRED_EXPR
    {
        p.error("cannot use starred expression here");
    }
}

/// Targets separated by commas, as after `for`; a tuple if there is a comma. Targets are
/// parsed at the level of `|`, so that `in` ends them.
pub(super) fn star_targets(p: &mut Parser<'_>) -> Option<Expr> {
    tuple(p, star_target)
}

/// A target, or `'*' target`.
pub(super) fn star_target(p: &mut Parser<'_>) -> Option<Expr> {
    if p.at(STAR) { Some(starred(p, bitwise_or)) } else { bitwise_or(p) }
}

/// `element {',' element} [',']`, as a tuple if there is a comma.
fn tuple(p: &mut Parser<'_>, element: fn(&mut Parser<'_>) -> Option<Expr>) -> Option<Expr> {
    let first = element(p)?;
    if !p.at(COMMA) {
        return Some(first);
    }
    let m = first.marker.precede(p);
    let target = sequence(p, first, element);
    Some(Expr { marker: m.complete(p, TUPLE_EXPR), target })
}

/// The elements after `first` in a comma-separated sequence, with an optional trailing
/// comma. Returns the target of the whole sequence.
fn sequence(p: &mut Parser<'_>, first: Expr, element: fn(&mut Parser<'_>) -> Option<Expr>) -> Target {
    let mut target = Target::Sequence { starred: false }.add(first.target);
    while p.eat(COMMA) && at_expr_start(p) {
        match element(p) {
            Some(next) => target = target.add(next.target),
            None => break,
        }
    }
    target
}

/// `'*' operand`
fn starred(p: &mut Parser<'_>, operand: fn(&mut Parser<'_>) -> Option<Expr>) -> Expr {
    let m = p.start();
    p.bump();
    let target = match operand(p).map(|operand| operand.target) {
        Some(Target::Single | Target::Sequence { .. }) => Target::Starred,
        _ => Target::Invalid(STARRED_EXPR),
    };
    Expr { marker: m.complete(p, STARRED_EXPR), target }
}

fn star_named_expr(p: &mut Parser<'_>) -> Option<Expr> {
    if p.at(STAR) { Some(starred(p, bitwise_or)) } else { named_expr(p) }
}

/// An expression, or an assignment expression `name := value` where the grammar allows
/// one.
pub(super) fn named_expr(p: &mut Parser<'_>) -> Option<Expr> {
    if p.at(IDENT) && p.nth_at(1, COLON_EQ) {
        let m = p.start();
        let name = p.start();
        p.bump();
        name.complete(p, NAME);
        p.bump();
        expression(p);
        return Some(Expr::new(m.complete(p, NAMED_EXPR)));
    }
    let value = expression(p)?;
    if !p.at(COLON_EQ) {
        return Some(value);
    }
    p.error(format!("cannot use assignment expressions with {}", crate::PYTHON.describe(value.kind())));
    let m = value.marker.precede(p);
    p.bump();
    expression(p);
    Some(Expr::new(m.complete(p, NAMED_EXPR)))
}

/// A lambda, or a conditional expression, or anything of higher precedence.
pub(super) fn expression(p: &mut Parser<'_>) -> Option<Expr> {
    if p.at(LAMBDA_KW) {
        return Some(Expr::new(lambda(p)));
    }
    let body = binary(p, OR)?;
    if !p.at(IF_KW) {
        return Some(body);
    }
    let m = body.marker.precede(p);
    p.bump();
    binary(p, OR);
    if p.eat(ELSE_KW) {
        if enter(p) {
            expression(p);
            p.leave();
        }
    } else {
        p.error("expected 'else' after 'if' expression");
    }
    Some(Expr::new(m.complete(p, CONDITIONAL_EXPR)))
}

fn lambda(p: &mut Parser<'_>) -> CompletedMarker {
    let m = p.start();
    p.bump();
    if !p.at(COLON) {
        signatures::lambda_parameters(p);
    }
    p.expect(COLON);
    if enter(p) {
        expression(p);
        p.leave();
    }
    m.complete(p, LAMBDA_EXPR)
}

const OR: u8 = 1;
const NOT: u8 = 3;
const COMPARE: u8 = 4;
const BIT_OR: u8 = 5;
const UNARY: u8 = 11;

/// Binding power of the binary operator at the current token, or zero.
fn infix(p: &Parser<'_>) -> u8 {
    match p.current() {
        OR_KW => OR,
        AND_KW => 2,
        LT | GT | EQ_EQ | GT_EQ | LT_EQ | BANG_EQ | IN_KW | IS_KW => COMPARE,
        NOT_KW if p.nth_at(1, IN_KW) => COMPARE,
        PIPE => BIT_OR,
        CARET => 6,
        AMP => 7,
        SHL | SHR => 8,
        PLUS | MINUS => 9,
        STAR | SLASH | SLASH_SLASH | PERCENT | AT => 10,
        _ => 0,
    }
}

fn bitwise_or(p: &mut Parser<'_>) -> Option<Expr> {
    binary(p, BIT_OR)
}

/// Binary operators of at least `min` binding power, left-associative. Comparisons
/// chain: `a < b < c` is one node.
fn binary(p: &mut Parser<'_>, min: u8) -> Option<Expr> {
    if !enter(p) {
        return None;
    }
    let mut lhs = prefix(p, min);
    if let Some(mut done) = lhs {
        loop {
            let power = infix(p);
            if power == 0 || power < min {
                break;
            }
            let m = done.marker.precede(p);
            if power == COMPARE {
                while infix(p) == COMPARE {
                    if p.at(NOT_KW) || p.at(IS_KW) && p.nth_at(1, NOT_KW) {
                        p.bump();
                    }
                    p.bump();
                    binary(p, BIT_OR);
                }
                done = Expr::new(m.complete(p, COMPARE_EXPR));
            } else {
                p.bump();
                binary(p, power + 1);
                done = Expr::new(m.complete(p, BINARY_EXPR));
            }
        }
        lhs = Some(done);
    }
    p.leave();
    lhs
}

/// `not`, unary `+`, `-` and `~`, or a power.
fn prefix(p: &mut Parser<'_>, min: u8) -> Option<Expr> {
    let operand = match p.current() {
        NOT_KW => {
            if min > NOT {
                p.error("`not` needs parentheses here");
            }
            NOT
        }
        PLUS | MINUS | TILDE => UNARY,
        _ => return power(p),
    };
    let m = p.start();
    p.bump();
    binary(p, operand);
    Some(Expr::new(m.complete(p, UNARY_EXPR)))
}

/// `await_primary ['**' factor]`: the power operator binds tighter than a unary operator
/// on its left and looser than one on its right, as in `-a ** -b`.
fn power(p: &mut Parser<'_>) -> Option<Expr> {
    let base = if p.at(AWAIT_KW) {
        let m = p.start();
        p.bump();
        primary(p);
        Expr::new(m.complete(p, AWAIT_EXPR))
    } else {
        primary(p)?
    };
    if !p.at(STAR_STAR) {
        return Some(base);
    }
    let m = base.marker.precede(p);
    p.bump();
    binary(p, UNARY);
    Some(Expr::new(m.complete(p, BINARY_EXPR)))
}

/// An atom followed by attributes, calls and subscripts.
fn primary(p: &mut Parser<'_>) -> Option<Expr> {
    let mut done = atom(p)?;
    loop {
        done = match p.current() {
            DOT => {
                let m = done.marker.precede(p);
                p.bump();
                p.expect(IDENT);
                Expr { marker: m.complete(p, ATTRIBUTE_EXPR), target: Target::Single }
            }
            L_PAREN => {
                let m = done.marker.precede(p);
                arguments(p, true);
                Expr::new(m.complete(p, CALL_EXPR))
            }
            L_BRACK => {
                let m = done.marker.precede(p);
                p.bump();
                subscript(p);
                close(p, R_BRACK);
                Expr { marker: m.complete(p, SUBSCRIPT_EXPR), target: Target::Single }
            }
            _ => return Some(done),
        };
    }
}

fn atom(p: &mut Parser<'_>) -> Option<Expr> {
    // The lexer has reported invalid characters already; skip them quietly.
    let invalid = p.at(SyntaxKind::UNKNOWN);
    while p.at(SyntaxKind::UNKNOWN) {
        let error = p.start();
        p.bump();
        error.complete(p, SyntaxKind::ERROR);
    }
    match p.current() {
        IDENT => {
            let m = p.start();
            p.bump();
            Some(Expr { marker: m.complete(p, NAME), target: Target::Single })
        }
        INT | FLOAT | IMAG | NONE_KW | TRUE_KW | FALSE_KW | ELLIPSIS => {
            let m = p.start();
            p.bump();
            Some(Expr::new(m.complete(p, LITERAL)))
        }
        STRING | FSTRING_START | TSTRING_START => Some(Expr::new(strings(p))),
        L_PAREN => Some(paren(p)),
        L_BRACK => Some(list(p)),
        L_BRACE => Some(dict_or_set(p)),
        _ => {
            if !invalid {
                p.error("expected expression");
            }
            None
        }
    }
}

/// Expects the closing bracket of a bracketed construct. Tokens left before it go into
/// an ERROR node, so an error inside brackets stays inside them; a closer of another
/// kind is left to the construct it belongs to.
fn close(p: &mut Parser<'_>, closer: SyntaxKind) {
    const CLOSERS: TokenSet = TokenSet::new(&[R_PAREN, R_BRACK, R_BRACE]);
    if p.expect(closer) || p.at_set(LINE_END) || p.at_set(CLOSERS) {
        return;
    }
    let error = p.start();
    while !p.at_set(CLOSERS) && !p.at_set(LINE_END) {
        skip_balanced(p);
    }
    error.complete(p, SyntaxKind::ERROR);
    p.eat(closer);
}

/// `()`, a parenthesized expression, a tuple, or a generator expression.
fn paren(p: &mut Parser<'_>) -> Expr {
    let m = p.start();
    p.bump();
    if p.eat(R_PAREN) {
        return Expr { marker: m.complete(p, TUPLE_EXPR), target: Target::Sequence { starred: false } };
    }
    if p.at(YIELD_KW) {
        yield_expr(p);
        close(p, R_PAREN);
        return Expr::new(m.complete(p, PAREN_EXPR));
    }
    let Some(first) = star_named_expr(p) else {
        close(p, R_PAREN);
        return Expr::new(m.complete(p, PAREN_EXPR));
    };
    let (kind, target) = if at_comprehension(p) {
        comprehension(p, first);
        (GENERATOR_EXPR, Target::Invalid(GENERATOR_EXPR))
    } else if p.at(COMMA) {
        (TUPLE_EXPR, sequence(p, first, star_named_expr))
    } else {
        if first.kind() == STARRED_EXPR {
            p.error("cannot use starred expression here");
        }
        let target =
            if first.target == Target::Starred { Target::Invalid(STARRED_EXPR) } else { first.target };
        (PAREN_EXPR, target)
    };
    close(p, R_PAREN);
    Expr { marker: m.complete(p, kind), target }
}

fn list(p: &mut Parser<'_>) -> Expr {
    let m = p.start();
    p.bump();
    let first = if p.at(R_BRACK) { None } else { star_named_expr(p) };
    let (kind, target) = match first {
        Some(first) if at_comprehension(p) => {
            comprehension(p, first);
            (LIST_COMP, Target::Invalid(LIST_COMP))
        }
        Some(first) => (LIST_EXPR, sequence(p, first, star_named_expr)),
        None => (LIST_EXPR, Target::Sequence { starred: false }),
    };
    close(p, R_BRACK);
    Expr { marker: m.complete(p, kind), target }
}

/// A dict, a set, or a comprehension of either.
fn dict_or_set(p: &mut Parser<'_>) -> Expr {
    let m = p.start();
    p.bump();
    let kind = if p.at(R_BRACE) {
        DICT_EXPR
    } else if p.at(STAR_STAR) {
        double_starred(p);
        if at_comprehension(p) {
            p.error("dict unpacking cannot be used in dict comprehension");
            comp_clauses(p);
            DICT_COMP
        } else {
            dict_entries(p);
            DICT_EXPR
        }
    } else if let Some(first) = star_named_expr(p) {
        if p.at(COLON) {
            if matches!(first.kind(), STARRED_EXPR | NAMED_EXPR) {
                p.error(format!("cannot use {} as a dict key", crate::PYTHON.describe(first.kind())));
            }
            let entry = first.marker.precede(p);
            p.bump();
            expression(p);
            entry.complete(p, DICT_ENTRY);
            if at_comprehension(p) {
                comp_clauses(p);
                DICT_COMP
            } else {
                dict_entries(p);
                DICT_EXPR
            }
        } else if at_comprehension(p) {
            comprehension(p, first);
            SET_COMP
        } else {
            sequence(p, first, star_named_expr);
            SET_EXPR
        }
    } else {
        SET_EXPR
    };
    close(p, R_BRACE);
    Expr::new(m.complete(p, kind))
}

/// The entries of a dict after the first one.
fn dict_entries(p: &mut Parser<'_>) {
    while p.eat(COMMA) && !p.at(R_BRACE) && !p.at_set(LINE_END) {
        if p.at(STAR_STAR) {
            double_starred(p);
            continue;
        }
        let Some(key) = expression(p) else { break };
        if p.at(COLON) {
            let entry = key.marker.precede(p);
            p.bump();
            expression(p);
            entry.complete(p, DICT_ENTRY);
        } else {
            p.error("':' expected after dictionary key");
        }
    }
}

fn double_starred(p: &mut Parser<'_>) {
    let m = p.start();
    p.bump();
    bitwise_or(p);
    m.complete(p, DOUBLE_STARRED_EXPR);
}

/// The clauses of a comprehension whose element is `element`.
fn comprehension(p: &mut Parser<'_>, element: Expr) {
    if element.kind() == STARRED_EXPR {
        p.error("iterable unpacking cannot be used in comprehension");
    }
    comp_clauses(p);
}

/// `COMP_FOR {COMP_FOR | COMP_IF}`. Iterables and conditions are parsed at the level of
/// `or`, so that a following `if` starts the next clause.
fn comp_clauses(p: &mut Parser<'_>) {
    while at_comprehension(p) {
        let m = p.start();
        p.eat(ASYNC_KW);
        p.bump();
        if let Some(targets) = star_targets(p) {
            check_target(p, targets, Use::Assign);
        }
        if p.expect(IN_KW) {
            binary(p, OR);
        }
        m.complete(p, COMP_FOR);
        while p.at(IF_KW) {
            let m = p.start();
            p.bump();
            binary(p, OR);
            m.complete(p, COMP_IF);
        }
    }
}

/// `'(' {argument ','} ')'`. A generator expression may be the only argument, sharing
/// the parentheses, where `generator` allows it.
pub(super) fn arguments(p: &mut Parser<'_>, generator: bool) {
    const STOP: TokenSet = TokenSet::new(&[COMMA, R_PAREN]).union(LINE_END);
    let m = p.start();
    p.bump();
    let (mut keyword, mut unpacked, mut count) = (false, false, 0);
    while !p.at(R_PAREN) && !p.at_set(LINE_END) {
        let before = p.position();
        match p.current() {
            STAR => {
                if unpacked {
                    p.error("iterable argument unpacking follows keyword argument unpacking");
                }
                starred(p, expression);
            }
            STAR_STAR => {
                unpacked = true;
                let arg = p.start();
                p.bump();
                expression(p);
                arg.complete(p, DOUBLE_STARRED_EXPR);
            }
            IDENT if p.nth_at(1, EQ) => {
                keyword = true;
                let arg = p.start();
                p.bump();
                p.bump();
                expression(p);
                arg.complete(p, KEYWORD_ARG);
            }
            _ => {
                if unpacked {
                    p.error("positional argument follows keyword argument unpacking");
                } else if keyword {
                    p.error("positional argument follows keyword argument");
                }
                if let Some(arg) = named_expr(p) {
                    if p.at(EQ) {
                        p.error("expression cannot contain assignment, perhaps you meant \"==\"?");
                        let kwarg = arg.marker.precede(p);
                        p.bump();
                        expression(p);
                        kwarg.complete(p, KEYWORD_ARG);
                    } else if at_comprehension(p) {
                        let genexp = arg.marker.precede(p);
                        comp_clauses(p);
                        genexp.complete(p, GENERATOR_EXPR);
                        if !generator || count > 0 || p.at(COMMA) {
                            p.error("Generator expression must be parenthesized");
                        }
                    }
                }
            }
        }
        count += 1;
        if p.position() == before {
            error_bump(p, "expected argument", STOP);
        }
        if !p.eat(COMMA) {
            break;
        }
    }
    close(p, R_PAREN);
    m.complete(p, ARG_LIST);
}

/// What is between the brackets of a subscript: one slice or expression, or several as
/// a tuple.
fn subscript(p: &mut Parser<'_>) {
    let Some(first) = slice(p) else { return };
    if p.at(COMMA) {
        let m = first.marker.precede(p);
        while p.eat(COMMA) && (at_expr_start(p) || p.at(COLON)) {
            slice(p);
        }
        m.complete(p, TUPLE_EXPR);
    }
}

/// `[Expr] ':' [Expr] [':' [Expr]]`, or an expression.
fn slice(p: &mut Parser<'_>) -> Option<Expr> {
    if p.at(STAR) {
        return Some(starred(p, expression));
    }
    let lower = if p.at(COLON) { None } else { Some(named_expr(p)?) };
    if !p.at(COLON) {
        return lower;
    }
    if lower.is_some_and(|lower| lower.kind() == NAMED_EXPR) {
        p.error("an assignment expression in a slice needs parentheses");
    }
    let m = match lower {
        Some(lower) => lower.marker.precede(p),
        None => p.start(),
    };
    p.bump();
    let bound_follows = |p: &Parser<'_>| !(p.at(COLON) || p.at(COMMA) || p.at(R_BRACK) || p.at_set(LINE_END));
    if bound_follows(p) {
        expression(p);
    }
    if p.eat(COLON) && bound_follows(p) {
        expression(p);
    }
    Some(Expr::new(m.complete(p, SLICE)))
}

/// Adjacent string literals, f-strings and t-strings, which form one string. Bytes do
/// not mix with the others, and t-strings with nothing else.
pub(super) fn strings(p: &mut Parser<'_>) -> CompletedMarker {
    let m = p.start();
    let (mut bytes, mut text, mut template) = (false, false, false);
    loop {
        match p.current() {
            STRING => {
                let mut prefix = p.current_text().iter().take_while(|b| b.is_ascii_alphabetic());
                if prefix.any(|&b| b == b'b' || b == b'B') {
                    bytes = true;
                } else {
                    text = true;
                }
            }
            FSTRING_START => text = true,
            TSTRING_START => template = true,
            _ => break,
        }
        if template && (bytes || text) {
            p.error("cannot mix t-string literals with string or bytes literals");
        } else if bytes && text {
            p.error("cannot mix bytes and nonbytes literals");
        }
        match p.current() {
            FSTRING_START => fstring(p, false),
            TSTRING_START => fstring(p, true),
            _ => p.bump(),
        }
    }
    m.complete(p, STRING_LIT)
}

/// An f-string, or a t-string if `template`.
fn fstring(p: &mut Parser<'_>, template: bool) {
    let (middle, end, kind) = if template {
        (TSTRING_MIDDLE, TSTRING_END, TSTRING)
    } else {
        (FSTRING_MIDDLE, FSTRING_END, FSTRING)
    };
    let m = p.start();
    p.bump();
    loop {
        if p.at(middle) {
            p.bump();
        } else if p.at(L_BRACE) {
            replacement_field(p, middle);
        } else {
            break;
        }
    }
    p.expect(end);
    m.complete(p, kind);
}

/// `'{' Exprs ['='] ['!' IDENT] [':' FORMAT_SPEC] '}'`
fn replacement_field(p: &mut Parser<'_>, middle: SyntaxKind) {
    if !enter(p) {
        return;
    }
    let m = p.start();
    p.bump();
    if p.at(R_BRACE) || p.at(BANG) || p.at(COLON) || p.at(EQ) {
        p.error("f-string: valid expression required before '}'");
    } else {
        rhs(p);
    }
    p.eat(EQ);
    if p.at(BANG) {
        let end = p.current_range().end;
        p.bump();
        if p.at(IDENT) {
            if p.current_range().start != end {
                p.error("f-string: conversion type must come right after the exclamation mark");
            } else if !matches!(p.current_text(), b"s" | b"r" | b"a") {
                let found = String::from_utf8_lossy(p.current_text()).into_owned();
                p.error(format!(
                    "f-string: invalid conversion character '{found}': expected 's', 'r', or 'a'"
                ));
            }
            p.bump();
        } else {
            p.error("f-string: missing conversion character");
        }
    }
    if p.eat(COLON) && (p.at(middle) || p.at(L_BRACE)) {
        let spec = p.start();
        loop {
            if p.at(middle) {
                p.bump();
            } else if p.at(L_BRACE) {
                replacement_field(p, middle);
            } else {
                break;
            }
        }
        spec.complete(p, FORMAT_SPEC);
    }
    close(p, R_BRACE);
    m.complete(p, REPLACEMENT_FIELD);
    p.leave();
}
