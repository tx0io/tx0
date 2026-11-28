//! Scans ahead over token kinds, without building anything, for the decisions that the
//! next token alone does not settle. Scans jump over brackets and type arguments with the
//! closers the lexer matched, and stop within the construct they look at.

use tx0_syntax::{SyntaxKind, TokenSet};

use super::P;
use crate::kind::contextual::{
    AND, ASYNC, AWAIT, FILE, MANAGED, OR, PARTIAL, RECORD, REQUIRED, SCOPED, UNMANAGED, VAR, WHEN, YIELD,
};
use crate::kind::*;

/// How a type is read where it is scanned.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Mode {
    /// In a declaration: `?` and `*` belong to the type.
    Decl,
    /// In an expression, as in a cast, after `as` or in `typeof`: `?` belongs to the type
    /// only when the token after it cannot start an expression, so that `x as T ? a : b`
    /// stays a conditional.
    Expr,
    /// In a pattern, where a type is never nullable and never a pointer.
    Pattern,
}

/// What a scan found out about a type.
#[derive(Clone, Copy, Debug)]
pub(super) struct TypeScan {
    /// Index of the first token after the type.
    pub(super) end: usize,
    /// The type is a name or a dotted name, without type arguments or anything around it,
    /// so that it could also be an expression.
    pub(super) simple: bool,
    /// The type is a predefined type such as `int`, with or without `?`, `[]` or `*`.
    pub(super) predefined: bool,
    /// The type is a pointer or function pointer.
    pub(super) pointer: bool,
}

/// Tokens that can start an expression.
pub(super) const EXPR_START: TokenSet = LITERALS.union(PREDEFINED_TYPES).union(TokenSet::new(&[
    IDENT,
    INTERP_START,
    L_PAREN,
    L_BRACK,
    BANG,
    TILDE,
    MINUS,
    PLUS,
    PLUS2,
    MINUS2,
    AMP,
    STAR,
    CARET,
    DOT2,
    NEW_KW,
    THIS_KW,
    BASE_KW,
    TYPEOF_KW,
    SIZEOF_KW,
    DEFAULT_KW,
    CHECKED_KW,
    UNCHECKED_KW,
    DELEGATE_KW,
    STACKALLOC_KW,
    THROW_KW,
    REF_KW,
    STATIC_KW,
]));

/// Tokens after the `>` of a candidate list of type arguments that make it type
/// arguments: tokens that cannot continue a comparison.
const AFTER_TYPE_ARGS: TokenSet = TokenSet::new(&[
    L_PAREN,
    R_PAREN,
    R_BRACK,
    R_BRACE,
    COLON,
    SEMICOLON,
    COMMA,
    DOT,
    QUESTION,
    EQ2,
    NEQ,
    PIPE,
    CARET,
    AMP2,
    PIPE2,
    AMP,
    L_BRACK,
    FAT_ARROW,
    INTERP_CLOSE,
    QUESTION2,
    SyntaxKind::EOF,
]);

/// Keywords after `(T)` that make it a cast when `T` is not a predefined type: those that
/// start an operand.
const CAST_FOLLOW: TokenSet = LITERALS.union(PREDEFINED_TYPES).union(TokenSet::new(&[
    IDENT,
    INTERP_START,
    L_PAREN,
    TILDE,
    BANG,
    NEW_KW,
    THIS_KW,
    BASE_KW,
    TYPEOF_KW,
    SIZEOF_KW,
    DEFAULT_KW,
    CHECKED_KW,
    UNCHECKED_KW,
    DELEGATE_KW,
    STACKALLOC_KW,
]));

/// Tokens after a type and a name that make a statement a declaration.
const AFTER_DECLARED_NAME: TokenSet = TokenSet::new(&[EQ, SEMICOLON, COMMA]);

/// Scans nested deeper than this give up, which keeps them linear on pathological input.
const SCAN_DEPTH: u32 = 64;

impl P<'_, '_> {
    /// Scans a type starting at `index`.
    pub(super) fn scan_type(&self, index: usize, mode: Mode) -> Option<TypeScan> {
        self.scan_type_at(index, mode, 0)
    }

    fn scan_type_at(&self, index: usize, mode: Mode, depth: u32) -> Option<TypeScan> {
        if depth > SCAN_DEPTH {
            return None;
        }
        let mut i = index;
        let mut simple = false;
        let mut predefined = false;
        let mut pointer = false;
        match self.kind_at(i) {
            REF_KW if mode == Mode::Decl => {
                i += 1;
                if self.kind_at(i) == READONLY_KW {
                    i += 1;
                }
                let inner = self.scan_type_at(i, mode, depth + 1)?;
                return Some(TypeScan { end: inner.end, simple: false, predefined: false, pointer: false });
            }
            kind if PREDEFINED_TYPES.contains(kind) => {
                i += 1;
                predefined = true;
            }
            IDENT => {
                i = self.scan_named(i)?;
                simple = (index..i).all(|at| matches!(self.kind_at(at), IDENT | DOT));
            }
            L_PAREN => {
                i = self.scan_tuple(i, depth)?;
            }
            DELEGATE_KW if self.kind_at(i + 1) == STAR => {
                i += 2;
                if self.kind_at(i) == IDENT && matches!(self.contextual_at(i), MANAGED | UNMANAGED) {
                    i += 1;
                    if self.kind_at(i) == L_BRACK {
                        i = self.closer(i)? + 1;
                    }
                }
                if self.kind_at(i) != LT {
                    return None;
                }
                i = self.closer(i)? + 1;
                pointer = true;
            }
            _ => return None,
        }
        loop {
            match self.kind_at(i) {
                QUESTION if self.nullable_at(i, mode) => {}
                L_BRACK if matches!(self.kind_at(i + 1), COMMA | R_BRACK) => {
                    let close = self.closer(i)?;
                    if (i + 1..close).any(|at| self.kind_at(at) != COMMA) {
                        break;
                    }
                    i = close;
                }
                STAR if self.pointer_at(i, mode) => pointer = true,
                _ => break,
            }
            i += 1;
            simple = false;
        }
        Some(TypeScan { end: i, simple, predefined, pointer })
    }

    /// `(IDENT '::')? IDENT TypeArgs? ('.' IDENT TypeArgs?)*`, returning the index after it.
    fn scan_named(&self, mut i: usize) -> Option<usize> {
        if self.kind_at(i + 1) == COLON2 && self.kind_at(i + 2) == IDENT {
            i += 2;
        }
        loop {
            if self.kind_at(i) != IDENT {
                return None;
            }
            i += 1;
            if self.kind_at(i) == LT {
                i = self.closer(i)? + 1;
            }
            if self.kind_at(i) == DOT && self.kind_at(i + 1) == IDENT {
                i += 1;
            } else {
                return Some(i);
            }
        }
    }

    /// `'(' Type IDENT? (',' Type IDENT?)+ ')'`, returning the index after it.
    fn scan_tuple(&self, open: usize, depth: u32) -> Option<usize> {
        let close = self.closer(open)?;
        let mut i = open + 1;
        let mut elements = 0;
        loop {
            let element = self.scan_type_at(i, Mode::Decl, depth + 1)?;
            i = element.end;
            if self.kind_at(i) == IDENT {
                i += 1;
            }
            elements += 1;
            match self.kind_at(i) {
                COMMA => i += 1,
                R_PAREN if i == close && elements >= 2 => return Some(close + 1),
                _ => return None,
            }
        }
    }

    /// Whether the `?` at `index` makes the type before it nullable.
    pub(super) fn nullable_at(&self, index: usize, mode: Mode) -> bool {
        match mode {
            Mode::Decl => true,
            Mode::Pattern => {
                let next = self.kind_at(index + 1);
                let rank = next == L_BRACK
                    && self.closer(index + 1).is_some_and(|close| {
                        (index + 2..close).all(|i| self.kind_at(i) == COMMA)
                            && self.kind_at(close + 1) == IDENT
                    });
                rank || matches!(next, SEMICOLON | R_PAREN | COMMA)
            }
            Mode::Expr => {
                let next = self.kind_at(index + 1);
                if next == L_BRACK {
                    return matches!(self.kind_at(index + 2), COMMA | R_BRACK);
                }
                !EXPR_START.contains(next) || next == STATIC_KW
            }
        }
    }

    /// Whether the `*` at `index` makes the type before it a pointer.
    pub(super) fn pointer_at(&self, index: usize, mode: Mode) -> bool {
        match mode {
            Mode::Decl => true,
            Mode::Pattern => false,
            Mode::Expr => matches!(self.kind_at(index + 1), R_PAREN | COMMA | GT | STAR | L_BRACK | R_BRACK),
        }
    }

    /// Whether the `<` at `index` opens type arguments in an expression.
    pub(super) fn type_args_at(&self, index: usize) -> bool {
        self.closer(index).is_some_and(|close| AFTER_TYPE_ARGS.contains(self.kind_at(close + 1)))
    }

    /// What a statement starting at the current token is: a declaration of locals, a local
    /// function or something else. In a `foreach` header, a name followed by `in` also
    /// declares.
    pub(super) fn statement_shape(&self, in_foreach: bool) -> Shape {
        let mut i = self.pos();
        loop {
            match self.kind_at(i) {
                STATIC_KW | CONST_KW | VOLATILE_KW | UNSAFE_KW | EXTERN_KW => i += 1,
                IDENT if matches!(self.contextual_at(i), ASYNC | SCOPED) && self.modifier_follows(i + 1) => {
                    i += 1;
                }
                _ => break,
            }
        }
        let Some(ty) = self.scan_type(i, Mode::Decl) else { return Shape::Other };
        if self.kind_at(ty.end) != IDENT || (ty.end == i + 1 && self.contextual_at(i) == AWAIT) {
            return Shape::Other;
        }
        match self.kind_at(ty.end + 1) {
            kind if AFTER_DECLARED_NAME.contains(kind) => Shape::Decl,
            IN_KW if in_foreach => Shape::Decl,
            L_PAREN => Shape::Function,
            LT if self.closer(ty.end + 1).is_some_and(|c| self.kind_at(c + 1) == L_PAREN) => Shape::Function,
            _ => Shape::Other,
        }
    }

    /// Whether the token at `index`, after a contextual keyword, makes that keyword a
    /// modifier: it starts a type or is another modifier.
    pub(super) fn modifier_follows(&self, index: usize) -> bool {
        let kind = self.kind_at(index);
        kind == IDENT
            || PREDEFINED_TYPES.contains(kind)
            || MODIFIER_KEYWORDS.contains(kind)
            || matches!(
                kind,
                L_PAREN
                    | REF_KW
                    | IN_KW
                    | OUT_KW
                    | CLASS_KW
                    | STRUCT_KW
                    | INTERFACE_KW
                    | ENUM_KW
                    | DELEGATE_KW
                    | EVENT_KW
                    | IMPLICIT_KW
                    | EXPLICIT_KW
            )
    }

    /// Whether the identifier at `index` is a contextual modifier of a member.
    pub(super) fn contextual_modifier_at(&self, index: usize) -> bool {
        if self.kind_at(index) != IDENT {
            return false;
        }
        let word = self.contextual_at(index);
        if !matches!(word, PARTIAL | ASYNC | REQUIRED | FILE | SCOPED) {
            return false;
        }
        let next = self.kind_at(index + 1);
        if word == PARTIAL && next == IDENT {
            // `partial record`, `partial Task M()`, but not a field `partial x;`.
            return !matches!(self.kind_at(index + 2), SEMICOLON | EQ | COMMA);
        }
        self.modifier_follows(index + 1)
            && !(next == IDENT && matches!(self.kind_at(index + 2), SEMICOLON | EQ))
    }

    /// Whether the current token is `record` starting a record declaration.
    pub(super) fn at_record(&self, index: usize) -> bool {
        self.kind_at(index) == IDENT
            && self.contextual_at(index) == RECORD
            && match self.kind_at(index + 1) {
                CLASS_KW | STRUCT_KW => true,
                IDENT => {
                    matches!(self.kind_at(index + 2), L_PAREN | LT | L_BRACE | COLON | SEMICOLON)
                        || self.contextual_at(index + 2) == crate::kind::contextual::WHERE
                }
                _ => false,
            }
    }

    /// Whether a cast starts at the current `(`.
    pub(super) fn at_cast(&self) -> bool {
        let open = self.pos();
        let Some(close) = self.closer(open) else { return false };
        let Some(ty) = self.scan_type(open + 1, Mode::Expr) else { return false };
        if ty.end != close {
            return false;
        }
        let after = self.kind_at(close + 1);
        if ty.predefined || ty.pointer {
            return EXPR_START.contains(after) && (after != L_BRACK || ty.pointer);
        }
        if after == IDENT {
            // `(a) and b`, `(a) when` and the like belong to patterns and queries.
            return !matches!(self.contextual_at(close + 1), AND | OR | WHEN)
                || !(EXPR_START.contains(self.kind_at(close + 2)) || self.kind_at(close + 2) == L_BRACE);
        }
        // `(IEnumerable<T>)[a, b]` casts a collection expression; `(a)[0]` indexes.
        CAST_FOLLOW.contains(after) || (after == L_BRACK && !ty.simple)
    }

    /// Whether a lambda starts at the current token: `x =>`, `(...) =>`, the same after
    /// `async` or `static`, or after a return type.
    pub(super) fn at_lambda(&self) -> bool {
        let mut i = self.pos();
        // Attributes, as in `[Pure] x => x`.
        while self.kind_at(i) == L_BRACK {
            match self.closer(i) {
                Some(close) => i = close + 1,
                None => return false,
            }
        }
        if i > self.pos()
            && !matches!(
                self.kind_at(i),
                IDENT | L_PAREN | STATIC_KW | VOID_KW | INT_KW | BOOL_KW | STRING_KW | OBJECT_KW
            )
        {
            return false;
        }
        for _ in 0..3 {
            match self.kind_at(i) {
                IDENT if self.kind_at(i + 1) == FAT_ARROW => return true,
                L_PAREN => return self.closer(i).is_some_and(|c| self.kind_at(c + 1) == FAT_ARROW),
                STATIC_KW => i += 1,
                IDENT if self.contextual_at(i) == ASYNC => i += 1,
                _ => break,
            }
        }
        // A lambda with an explicit return type, as `int (x) => x`. In the type, `?` must
        // not take the `?` of a conditional, as in `a ? () => b : c`.
        if let Some(ty) = self.scan_type(i, Mode::Expr)
            && ty.end > i
            && self.kind_at(ty.end) == L_PAREN
        {
            return self.closer(ty.end).is_some_and(|c| self.kind_at(c + 1) == FAT_ARROW);
        }
        false
    }

    /// Whether the current `from` starts a query expression.
    pub(super) fn at_query(&self) -> bool {
        let i = self.pos() + 1;
        if self.kind_at(i) == IDENT && self.kind_at(i + 1) == IN_KW {
            return true;
        }
        self.scan_type(i, Mode::Decl)
            .is_some_and(|ty| self.kind_at(ty.end) == IDENT && self.kind_at(ty.end + 1) == IN_KW)
    }

    /// Whether the current `await` is the operator rather than a name.
    pub(super) fn at_await(&self) -> bool {
        let next = self.nth(1);
        EXPR_START.contains(next) && !matches!(next, L_BRACK) || matches!(next, USING_KW | FOREACH_KW)
    }

    /// Whether the current identifier is `yield` before `return` or `break`.
    pub(super) fn at_yield(&self) -> bool {
        self.at_contextual(YIELD) && matches!(self.nth(1), RETURN_KW | BREAK_KW)
    }

    /// Whether the current identifier is `await` followed by `using` or `foreach`.
    pub(super) fn at_await_statement(&self) -> bool {
        self.at_contextual(AWAIT) && matches!(self.nth(1), USING_KW | FOREACH_KW)
    }

    /// Whether `var` at the current token starts a deconstruction, `var (a, b)`.
    pub(super) fn at_var_designation(&self) -> bool {
        self.at_contextual(VAR)
            && self.nth_at(1, L_PAREN)
            && self.closer(self.pos() + 1).is_some_and(|c| {
                (self.pos() + 2..c).all(|i| matches!(self.kind_at(i), IDENT | COMMA | L_PAREN | R_PAREN))
            })
    }

    /// Whether the tokens at the current position are a declaration of a variable inside
    /// an expression, as in `out int x`, `(var a, var b) = ...` or `out var (a, b)`, ended
    /// by a token in `follow`.
    pub(super) fn at_declaration_expr(&self, follow: TokenSet) -> bool {
        if self.at_var_designation() {
            return true;
        }
        let Some(ty) = self.scan_type(self.pos(), Mode::Decl) else { return false };
        self.kind_at(ty.end) == IDENT
            && ty.end > self.pos()
            && follow.contains(self.kind_at(ty.end + 1))
            && !(self.contextual_at(self.pos()) == AWAIT && ty.end == self.pos() + 1)
    }
}

/// What a statement is, as far as a scan can tell.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Shape {
    Decl,
    Function,
    Other,
}
