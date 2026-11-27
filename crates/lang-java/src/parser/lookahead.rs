//! Scans ahead over token kinds, for the decisions the next token cannot make.
//!
//! Each scan follows the corresponding decision of the Java compiler's parser, so that
//! both read the same programs alike, and stops at the first token that settles the
//! question. Annotation arguments and type arguments are jumped over with the closers the
//! lexer matched.

use tx0_syntax::{SyntaxKind, TokenSet};

use super::P;
use crate::kind::*;

/// Names, as the compiler's scans see them: identifiers, contextual keywords, `_`, and
/// `assert` and `enum`, which were names in old versions of the language.
const LAX_NAMES: TokenSet = NAME_TOKENS.union(TokenSet::new(&[UNDERSCORE, ASSERT_KW, ENUM_KW]));

/// The index after the annotations starting at `at`, not counting `@interface`.
pub(super) fn skip_annotations(p: &P<'_, '_>, mut at: usize) -> usize {
    while p.kind_at(at) == AT && p.kind_at(at + 1) != INTERFACE_KW {
        at = skip_qualified_name(p, at + 1);
        if p.kind_at(at) == L_PAREN {
            match p.closer(at) {
                Some(closer) => at = closer + 1,
                None => return at,
            }
        }
    }
    at
}

/// The index after the qualified name starting at `at`.
fn skip_qualified_name(p: &P<'_, '_>, mut at: usize) -> usize {
    if !NAME_TOKENS.contains(p.kind_at(at)) {
        return at;
    }
    at += 1;
    while p.kind_at(at) == DOT && NAME_TOKENS.contains(p.kind_at(at + 1)) {
        at += 2;
    }
    at
}

/// What a scan over a type found.
#[derive(Clone, Copy)]
pub(super) struct TypeScan {
    /// The index after the type.
    pub(super) end: usize,
    /// Whether the type has type arguments or dimensions, so that it cannot be an
    /// expression.
    pub(super) only_type: bool,
}

/// Scans the type starting at `at`: annotations, a primitive type or a qualified name with
/// type arguments, and dimensions. A `<` without a matching `>` ends the type.
pub(super) fn scan_type(p: &P<'_, '_>, at: usize) -> Option<TypeScan> {
    if let Some((start, scan)) = p.last_scan.get()
        && start == at
    {
        return scan;
    }
    let scan = scan_type_uncached(p, at);
    p.last_scan.set(Some((at, scan)));
    scan
}

fn scan_type_uncached(p: &P<'_, '_>, at: usize) -> Option<TypeScan> {
    let mut at = skip_annotations(p, at);
    let mut only_type = false;
    let kind = p.kind_at(at);
    if PRIMITIVE_TYPES.contains(kind) {
        at += 1;
        only_type = true;
    } else if NAME_TOKENS.contains(kind) {
        loop {
            at += 1;
            if p.kind_at(at) == LT {
                let Some(closer) = p.closer(at) else { break };
                at = closer + 1;
                only_type = true;
            }
            if p.kind_at(at) == DOT {
                let next = skip_annotations(p, at + 1);
                if NAME_TOKENS.contains(p.kind_at(next)) {
                    at = next;
                    continue;
                }
            }
            break;
        }
    } else {
        return None;
    }
    loop {
        let next = skip_annotations(p, at);
        if p.kind_at(next) == L_BRACK && p.kind_at(next + 1) == R_BRACK {
            at = next + 2;
            only_type = true;
        } else {
            break;
        }
    }
    Some(TypeScan { end: at, only_type })
}

/// At the start of a statement: whether a type and a name follow, so that the statement
/// declares a local variable, as in `Map<K, V>[] x`. The compiler reads the start of the
/// statement as a type or an expression and decides at the name.
pub(super) fn local_variable_ahead(p: &P<'_, '_>) -> bool {
    scan_type(p, p.pos()).is_some_and(|scan| LAX_NAMES.contains(p.kind_at(scan.end)))
}

/// After a name in an expression: whether the name starts a type that cannot be an
/// expression, with type arguments or dimensions, before `::` or `.class`, as in
/// `List<String>::size` or `int[].class`.
pub(super) fn type_before_member_ahead(p: &P<'_, '_>) -> bool {
    let Some(scan) = scan_type(p, p.pos()) else { return false };
    scan.only_type
        && match p.kind_at(scan.end) {
            COLON2 => true,
            DOT => p.kind_at(scan.end + 1) == CLASS_KW,
            _ => false,
        }
}

/// After a name followed by `<` in an expression: whether the `<` opens type arguments of
/// a type, as in `A<B>::m` or `A<B>.C::m`, rather than a comparison. The compiler looks
/// for the matching `>` and what follows it.
pub(super) fn type_arguments_ahead(p: &P<'_, '_>, lt: usize) -> bool {
    let Some(closer) = p.closer(lt) else { return false };
    let next = skip_annotations(p, closer + 1);
    matches!(p.kind_at(next), DOT | L_BRACK | COLON2)
}

/// What a `(` in an expression starts.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Parens {
    Cast,
    /// A lambda whose parameters have types, or none.
    ExplicitLambda,
    /// A lambda whose parameters are names.
    ImplicitLambda,
    Expression,
}

/// Decides what the `(` at the current position starts, as the compiler does: it scans as
/// long as the tokens can belong to a type or to lambda parameters.
pub(super) fn parens(p: &P<'_, '_>, lambda_allowed: bool) -> Parens {
    let start = p.pos();
    let mut depth = 0i32;
    let mut seen_type = false;
    let mut default = Parens::Expression;
    let mut at = start;
    loop {
        let next = p.kind_at(at + 1);
        match p.kind_at(at) {
            COMMA => seen_type = true,
            EXTENDS_KW | SUPER_KW | DOT | AMP => {}
            QUESTION => {
                if matches!(next, EXTENDS_KW | SUPER_KW) {
                    seen_type = true;
                }
            }
            kind if PRIMITIVE_TYPES.contains(kind) => {
                if next == R_PAREN {
                    return Parens::Cast;
                } else if LAX_NAMES.contains(next) {
                    return Parens::ExplicitLambda;
                }
            }
            L_PAREN => {
                if at != start {
                    return Parens::Expression;
                } else if next == R_PAREN {
                    return Parens::ExplicitLambda;
                }
            }
            R_PAREN => {
                if seen_type {
                    return Parens::Cast;
                }
                return if cast_operand_start(next) { Parens::Cast } else { default };
            }
            kind if LAX_NAMES.contains(kind) => {
                if LAX_NAMES.contains(next) {
                    return Parens::ExplicitLambda;
                } else if next == R_PAREN && p.kind_at(at + 2) == ARROW {
                    return if lambda_allowed { Parens::ImplicitLambda } else { Parens::Expression };
                } else if depth == 0 && next == COMMA {
                    default = Parens::ImplicitLambda;
                }
                seen_type = false;
            }
            FINAL_KW | DOT3 => return Parens::ExplicitLambda,
            AT => {
                seen_type = true;
                let after = skip_annotations(p, at);
                if after == at {
                    return default;
                }
                at = after;
                continue;
            }
            L_BRACK => {
                let after = p.kind_at(at + 2);
                if next == R_BRACK && LAX_NAMES.contains(after) {
                    return Parens::ExplicitLambda;
                } else if next == R_BRACK && matches!(after, R_PAREN | AMP) {
                    return Parens::Cast;
                } else if next == R_BRACK {
                    seen_type = true;
                    at += 1;
                } else {
                    return Parens::Expression;
                }
            }
            LT => depth += 1,
            GT => {
                depth -= 1;
                if depth == 0 {
                    if matches!(next, R_PAREN | AMP) {
                        return Parens::Cast;
                    }
                    let after = p.kind_at(at + 2);
                    if LAX_NAMES.contains(next)
                        && (after == COMMA || after == R_PAREN && p.kind_at(at + 3) == ARROW)
                        || next == DOT3
                    {
                        return Parens::ExplicitLambda;
                    }
                    seen_type = true;
                } else if depth < 0 {
                    return Parens::Expression;
                }
            }
            _ => return default,
        }
        at += 1;
    }
}

/// Whether a token can start the operand of a cast to a reference type: not `+` or `-`,
/// which make `(a) - b` a subtraction.
fn cast_operand_start(kind: SyntaxKind) -> bool {
    const START: TokenSet = LITERALS
        .union(PRIMITIVE_TYPES)
        .union(LAX_NAMES)
        .union(TokenSet::new(&[BANG, TILDE, L_PAREN, THIS_KW, SUPER_KW, NEW_KW, SWITCH_KW]));
    START.contains(kind)
}

/// In a `case` label: whether a pattern follows rather than a constant expression. The
/// scan decides at a name after a type, at a `(` after a type, or at what ends the label.
pub(super) fn pattern_ahead(p: &P<'_, '_>) -> bool {
    let mut at = p.pos();
    let mut type_depth = 0i32;
    let mut paren_depth = 0i32;
    let mut pending = false;
    loop {
        let next = p.kind_at(at + 1);
        match p.kind_at(at) {
            kind if PRIMITIVE_TYPES.contains(kind) || kind != UNDERSCORE && LAX_NAMES.contains(kind) => {
                if type_depth == 0 && LAX_NAMES.contains(next) {
                    if paren_depth == 0 {
                        return true;
                    }
                    pending = true;
                } else if type_depth == 0 && paren_depth == 0 && matches!(next, ARROW | COMMA) {
                    return false;
                }
            }
            UNDERSCORE => {
                if type_depth == 0 && matches!(next, R_PAREN | COMMA) {
                    return true;
                } else if type_depth == 0 && LAX_NAMES.contains(next) {
                    if paren_depth == 0 {
                        return true;
                    }
                    pending = true;
                }
            }
            DOT | QUESTION | EXTENDS_KW | SUPER_KW | COMMA => {}
            LT => type_depth += 1,
            GT => {
                type_depth -= 1;
                if type_depth == 0 && next != DOT {
                    if LAX_NAMES.contains(next) || next == L_PAREN {
                        return true;
                    } else if !matches!(next, L_BRACK | AT) {
                        return false;
                    }
                } else if type_depth < 0 {
                    return false;
                }
            }
            AT => {
                let after = skip_annotations(p, at);
                if after == at {
                    return pending;
                }
                at = after;
                continue;
            }
            L_BRACK => {
                if next == R_BRACK && LAX_NAMES.contains(p.kind_at(at + 2)) {
                    return true;
                } else if next == R_BRACK {
                    at += 1;
                } else {
                    return pending;
                }
            }
            L_PAREN => {
                if next == R_PAREN {
                    return !(paren_depth != 0 && p.kind_at(at + 2) == ARROW);
                }
                paren_depth += 1;
            }
            R_PAREN => {
                paren_depth -= 1;
                if paren_depth == 0
                    && type_depth == 0
                    && next == WHEN_KW
                    && LAX_NAMES.contains(p.kind_at(at + 2))
                {
                    return true;
                }
            }
            ARROW => return paren_depth <= 0 && pending,
            FINAL_KW if paren_depth > 0 => return true,
            _ => return pending,
        }
        at += 1;
    }
}

/// At `yield` at the start of a statement: whether it starts a `yield` statement rather
/// than an expression that uses a variable or method named `yield`.
pub(super) fn yield_statement_ahead(p: &P<'_, '_>) -> bool {
    const OPERAND: TokenSet = LITERALS.union(PRIMITIVE_TYPES).union(NAME_TOKENS).union(TokenSet::new(&[
        PLUS, MINUS, UNDERSCORE, NEW_KW, SWITCH_KW, THIS_KW, SUPER_KW, BANG, TILDE, SEMICOLON,
    ]));
    let at = p.pos();
    match p.kind_at(at + 1) {
        PLUS2 | MINUS2 => p.kind_at(at + 2) != SEMICOLON,
        L_PAREN => {
            // `yield (x);` yields, `yield(a, b);` and `yield();` call a method, which the
            // language does not allow without a qualifier.
            let Some(closer) = p.closer(at + 1) else { return true };
            let mut comma = false;
            let mut index = at + 2;
            while index < closer {
                match p.kind_at(index) {
                    COMMA => comma = true,
                    L_PAREN | L_BRACK | L_BRACE | LT => {
                        if let Some(inner) = p.closer(index) {
                            index = inner;
                        }
                    }
                    _ => {}
                }
                index += 1;
            }
            !comma && closer != at + 2 || p.kind_at(closer + 1) == ARROW
        }
        next => OPERAND.contains(next),
    }
}

/// At `sealed` or `non` in modifiers: whether it is the modifier `sealed` or
/// `non-sealed`, which takes as much as the compiler takes: another modifier, an
/// annotation, a type declaration, or a type and a name. `after` is the index after it.
pub(super) fn sealed_modifier_ahead(p: &P<'_, '_>, mut after: usize, local: bool) -> bool {
    // The look is bounded, so that a long run of modifiers costs linear time.
    for _ in 0..32 {
        let kind = p.kind_at(after);
        match kind {
            AT => {
                if p.kind_at(after + 1) == INTERFACE_KW {
                    return true;
                }
                after = skip_annotations(p, after);
            }
            ABSTRACT_KW | STATIC_KW | FINAL_KW | STRICTFP_KW | CLASS_KW | INTERFACE_KW | ENUM_KW => {
                return true;
            }
            PUBLIC_KW | PROTECTED_KW | PRIVATE_KW => return !local,
            _ if PRIMITIVE_TYPES.contains(kind) => return true,
            _ if NAME_TOKENS.contains(kind) => {
                if kind == RECORD_KW && NAME_TOKENS.contains(p.kind_at(after + 1)) {
                    return true;
                } else if p.non_sealed_at(after) {
                    after += 3;
                } else if kind == SEALED_KW {
                    after += 1;
                } else {
                    match p.kind_at(after + 1) {
                        next if NAME_TOKENS.contains(next) || next == DOT || next == LT => return true,
                        AT => after += 1,
                        _ => return false,
                    }
                }
            }
            _ => return false,
        }
    }
    false
}
