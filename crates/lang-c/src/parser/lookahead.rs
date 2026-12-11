//! Decisions that need more than the next token: whether a name is a type, whether a
//! statement declares something, whether `(` starts a cast, and what a name among
//! specifiers is. Scans look at token kinds without building anything and jump over
//! brackets with the closers the lexer matched, so each stays within the construct it
//! looks at, and their number is bounded per token.
//!
//! The rules, in file mode, where macros are unknown:
//!
//! - A name is a type if it was declared with `typedef` earlier in the file, if it ends in
//!   `_t`, or if it is one of a few common type names such as `FILE`, `va_list` or the
//!   kernel's `u32`.
//! - A statement that starts with a name declares something if the name is a type, or if
//!   it is followed by another name, by a type keyword or qualifier, by stars and a name
//!   and then `;`, `=`, `,` or `[`, or by a macro call and then such a declarator, as in
//!   `STACK_OF(X509) *certs = NULL;`.
//! - `(` starts a cast or a compound literal if a type keyword follows; or a name, stars
//!   and `)`; or two names and `)`; or `(T)` followed by `{`, or by an operand that could
//!   not continue an expression, such as a name, a literal, `~` or `!`. If `T` is a type,
//!   `(T)` before `(`, `-`, `+`, `*`, `&`, `++` and `--` is a cast as well.
//! - Among specifiers, see [`ident_role`].

use tx0_syntax::{SyntaxKind, TokenSet};

use super::P;
use crate::kind::*;

/// Type names common enough in C code to know without their declaration. They start out
/// in the parser's set of type names.
pub(super) const KNOWN_TYPES: [&[u8]; 36] = [
    b"FILE",
    b"DIR",
    b"va_list",
    b"__builtin_va_list",
    b"__gnuc_va_list",
    b"jmp_buf",
    b"sigjmp_buf",
    b"fd_set",
    b"u8",
    b"u16",
    b"u32",
    b"u64",
    b"s8",
    b"s16",
    b"s32",
    b"s64",
    b"__u8",
    b"__u16",
    b"__u32",
    b"__u64",
    b"__s8",
    b"__s16",
    b"__s32",
    b"__s64",
    b"__le16",
    b"__le32",
    b"__le64",
    b"__be16",
    b"__be32",
    b"__be64",
    b"__wsum",
    b"__sum16",
    b"__int128_t",
    b"__uint128_t",
    b"_Float128",
    b"wchar_t",
];

/// Keywords that start declaration specifiers.
pub(super) const SPECIFIER_START: TokenSet =
    STORAGE.union(TYPE_KEYWORDS).union(QUALIFIERS).union(TokenSet::new(&[
        STRUCT_KW,
        UNION_KW,
        ENUM_KW,
        TYPEOF_KW,
        TYPEOF_UNQUAL_KW,
        ALIGNAS_KW,
        ATTRIBUTE_KW,
        DECLSPEC_KW,
        BITINT_KW,
    ]));

/// Keywords that start a type name: specifiers without storage classes.
pub(super) const TYPE_START: TokenSet = TYPE_KEYWORDS.union(QUALIFIERS).union(TokenSet::new(&[
    STRUCT_KW,
    UNION_KW,
    ENUM_KW,
    TYPEOF_KW,
    TYPEOF_UNQUAL_KW,
    BITINT_KW,
    ATTRIBUTE_KW,
    ALIGNAS_KW,
]));

/// Tokens that start an operand and cannot continue an expression.
const OPERAND_ONLY: TokenSet = LITERALS.union(TokenSet::new(&[
    IDENT,
    TILDE,
    BANG,
    SIZEOF_KW,
    ALIGNOF_KW,
    GENERIC_KW,
    BUILTIN_KW,
    EXTENSION_KW,
    REAL_KW,
    IMAG_KW,
]));

/// Tokens that start an operand and could also continue an expression as an operator.
const OPERAND_OR_OPERATOR: TokenSet = TokenSet::new(&[L_PAREN, MINUS, PLUS, STAR, AMP, PLUS2, MINUS2, AMP2]);

/// Whether the identifier at `index` is known as a type.
pub(super) fn is_type_name(p: &P<'_, '_>, index: usize) -> bool {
    let name = p.text_at(index);
    name.len() > 2 && name.ends_with(b"_t") || p.typedefs.contains(name)
}

/// Whether a name looks like an attribute macro: it starts with two underscores, or is
/// written in capitals, such as `__init` or `SQLITE_API`.
pub(super) fn looks_like_attribute(p: &P<'_, '_>, index: usize) -> bool {
    let name = p.text_at(index);
    name.starts_with(b"__")
        || name.len() > 1
            && name.iter().any(u8::is_ascii_uppercase)
            && name.iter().all(|&b| b.is_ascii_uppercase() || b.is_ascii_digit() || b == b'_')
}

/// What a name among the specifiers of a declaration is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Role {
    /// The type, as a `TYPEDEF_NAME`.
    Type,
    /// A macro that is not the type, as a `MACRO_SPECIFIER`, with its arguments if any.
    Macro,
    /// The name of the declarator: the specifiers end before it.
    Declarator,
}

/// What the name at `index` is among specifiers, given whether a type has been seen and
/// whether the declaration can do without a declarator, as a type name can.
///
/// - A name followed by another name is a specifier, unless a type was seen, the name does
///   not look like an attribute macro and the next one does, as in `int x __read_mostly`.
///   Without a type, it is the type unless it looks like an attribute macro and the next
///   name could be the type, as in `SQLITE_API sqlite3_int64 f(void)`.
/// - A name followed by a type keyword is a macro, and one followed by a qualifier or a
///   storage class the type, if none was seen.
/// - A name followed by `*` is the type, or a macro after the type, as in `char __user *p`.
/// - A name followed by a parenthesis is a macro if a name, a star or a specifier follows
///   the closing parenthesis, as in `__printf(1, 2) int f(...)`, unless it is the
///   identifier list of a K&R definition, as in `int f(a, b) int a, b; {`.
/// - Otherwise the name is the declarator, or in a type name without a declarator, the
///   type.
pub(super) fn ident_role(p: &P<'_, '_>, index: usize, type_seen: bool, abstract_only: bool) -> Role {
    let next = p.kind_at(index + 1);
    if abstract_only {
        // No declarator can follow: the name is the type, or a macro beside it.
        let macro_before = match next {
            IDENT => !is_type_name(p, index) || is_type_name(p, index + 1),
            _ => TYPE_KEYWORDS.contains(next) || matches!(next, STRUCT_KW | UNION_KW | ENUM_KW | TYPEOF_KW),
        };
        return if type_seen || macro_before { Role::Macro } else { Role::Type };
    }
    match next {
        IDENT => {
            if !type_seen && is_type_name(p, index) {
                Role::Type
            } else if !type_seen && is_type_name(p, index + 1) {
                Role::Macro
            } else if type_seen {
                if declarator_in_run(p, index) == index { Role::Declarator } else { Role::Macro }
            } else if p.kind_at(index + 2) == L_PAREN && params_ahead(p, index + 2) {
                // The next name is the name of a function.
                if looks_like_attribute(p, index) { Role::Macro } else { Role::Type }
            } else if looks_like_attribute(p, index) && can_be_type(p, index + 1) {
                Role::Macro
            } else {
                Role::Type
            }
        }
        STAR => {
            if type_seen {
                Role::Macro
            } else {
                Role::Type
            }
        }
        L_PAREN if matches!(p.kind_at(index + 2), STAR | CARET) => {
            // A parenthesized declarator, as in `T (*f)(void)`.
            if type_seen { Role::Macro } else { Role::Type }
        }
        L_PAREN => {
            let Some(closer) = p.closer(index + 1) else { return Role::Declarator };
            let after = p.kind_at(closer + 1);
            let specifier_after = matches!(after, IDENT | STAR)
                || SPECIFIER_START.contains(after) && !matches!(after, ATTRIBUTE_KW | DECLSPEC_KW);
            if kr_definition_ahead(p, index + 1) {
                return Role::Declarator;
            }
            // Nothing follows a function declarator but attributes, so a star or a plain
            // name after the parenthesis makes it a macro, as in `PyAPI_DATA(int) x;`.
            if after == STAR || after == IDENT && !looks_like_attribute(p, closer + 1) {
                return Role::Macro;
            }
            let params = params_ahead(p, index + 1);
            let attribute_last = type_seen
                && !params
                && looks_like_attribute(p, index)
                && matches!(after, SEMICOLON | COMMA | EQ);
            if specifier_after && !params || attribute_last { Role::Macro } else { Role::Declarator }
        }
        // After a type, a name at the end of its line ends the declaration, whose `;` is
        // missing, rather than being a macro before what starts the next one.
        _ if type_seen && p.newline_before(index + 1) && KEYWORDS.contains(next) => Role::Declarator,
        _ if TYPE_KEYWORDS.contains(next) || matches!(next, STRUCT_KW | UNION_KW | ENUM_KW | TYPEOF_KW) => {
            Role::Macro
        }
        ATTRIBUTE_KW | DECLSPEC_KW if type_seen => {
            // A name followed by attributes: the declarator, unless a name or star follows
            // them, as in `int ret __attribute__((unused)) = 0;`.
            let mut at = index + 1;
            while matches!(p.kind_at(at), ATTRIBUTE_KW | DECLSPEC_KW) {
                match p.closer(at + 1) {
                    Some(closer) => at = closer + 1,
                    None => return Role::Declarator,
                }
            }
            if matches!(p.kind_at(at), IDENT | STAR) { Role::Macro } else { Role::Declarator }
        }
        _ if QUALIFIERS.contains(next)
            || STORAGE.contains(next)
            || matches!(next, ATTRIBUTE_KW | DECLSPEC_KW) =>
        {
            if type_seen || looks_like_attribute(p, index) && !is_type_name(p, index) {
                Role::Macro
            } else {
                Role::Type
            }
        }
        // The type of an unnamed bit-field, as in `u8 :1;`.
        COLON if !type_seen => Role::Type,
        _ => Role::Declarator,
    }
}

/// Of a run of names after the type, the one that is the declarator: the last if it is
/// followed by parameters, as in `void notrace __init f(void)`, and otherwise the first
/// that does not look like an attribute macro, as in `int x __read_mostly`, or the last.
fn declarator_in_run(p: &P<'_, '_>, start: usize) -> usize {
    let mut at = start;
    let mut first_plain = None;
    for _ in 0..8 {
        if first_plain.is_none() && !looks_like_attribute(p, at) {
            first_plain = Some(at);
        }
        match p.kind_at(at + 1) {
            IDENT => at += 1,
            L_PAREN if params_ahead(p, at + 1) => return at,
            _ => break,
        }
    }
    first_plain.unwrap_or(at)
}

/// Whether the parenthesis at `open` holds parameter declarations rather than the
/// arguments of a macro: it is empty, or starts with `...`, a specifier keyword, or a name
/// followed by a name, a star or a parenthesis; or it is the identifier list of a K&R
/// definition.
pub(super) fn params_ahead(p: &P<'_, '_>, open: usize) -> bool {
    let first = p.kind_at(open + 1);
    let Some(closer) = p.closer(open) else { return false };
    // Parameters hold names, keywords, stars, commas and brackets only.
    let mut at = open + 1;
    while at < closer {
        match p.kind_at(at) {
            L_PAREN | L_BRACK => at = p.closer(at).unwrap_or(closer),
            IDENT | STAR | COMMA | DOT3 => {}
            kind if KEYWORDS.contains(kind) => {}
            _ => return false,
        }
        at += 1;
    }
    match first {
        R_PAREN | DOT3 => true,
        IDENT => match p.kind_at(open + 2) {
            IDENT | STAR | L_PAREN => true,
            COMMA | R_PAREN => kr_definition_ahead(p, open) || is_type_name(p, open + 1),
            _ => false,
        },
        _ => SPECIFIER_START.contains(first) || first == L_BRACK && p.kind_at(open + 2) == L_BRACK,
    }
}

/// Whether the name at `index`, right after the body of a struct, union or enum, is an
/// attribute macro, as in `} __packed;` or `} __aligned(8) x;`.
pub(super) fn attribute_after_body(p: &P<'_, '_>, index: usize) -> bool {
    if !p.text_at(index).starts_with(b"__") {
        return false;
    }
    let after = match p.kind_at(index + 1) {
        L_PAREN => match p.closer(index + 1) {
            Some(closer) => closer + 1,
            None => return false,
        },
        _ => index + 1,
    };
    matches!(p.kind_at(after), SEMICOLON | IDENT)
}

/// Whether the name at `index` is followed by what makes it a specifier rather than a
/// declarator: another name, a star or a specifier keyword.
fn can_be_type(p: &P<'_, '_>, index: usize) -> bool {
    let next = p.kind_at(index + 1);
    matches!(next, IDENT | STAR) || SPECIFIER_START.contains(next)
}

/// Whether the parenthesis at `open` holds the identifier list of a K&R definition and is
/// followed by parameter declarations and the body.
pub(super) fn kr_definition_ahead(p: &P<'_, '_>, open: usize) -> bool {
    let Some(closer) = p.closer(open) else { return false };
    let mut at = open + 1;
    while at < closer {
        if p.kind_at(at) != IDENT || !matches!(p.kind_at(at + 1), COMMA | R_PAREN) {
            return false;
        }
        at += 2;
    }
    at > open + 1 && kr_declarations_ahead(p, closer + 1)
}

/// Whether K&R parameter declarations start at `at` and lead to the body: declarations,
/// each starting with a specifier or a name and a name or star, up to `{`.
pub(super) fn kr_declarations_ahead(p: &P<'_, '_>, mut at: usize) -> bool {
    const LIMIT: usize = 64;
    for count in 0..LIMIT {
        let kind = p.kind_at(at);
        if kind == L_BRACE {
            return count > 0;
        }
        let starts = SPECIFIER_START.contains(kind)
            || kind == IDENT && (is_type_name(p, at) || matches!(p.kind_at(at + 1), IDENT | STAR));
        if !starts {
            return false;
        }
        // To the `;` that ends the declaration.
        loop {
            match p.kind_at(at) {
                SEMICOLON => break,
                L_PAREN | L_BRACK => match p.closer(at) {
                    Some(closer) => at = closer,
                    None => return false,
                },
                L_BRACE | R_BRACE | R_PAREN | R_BRACK | EQ => return false,
                kind if kind == SyntaxKind::EOF => return false,
                _ => {}
            }
            at += 1;
        }
        at += 1;
    }
    false
}

/// Whether a declaration starts at the current token, in a block.
pub(super) fn at_declaration(p: &P<'_, '_>) -> bool {
    let at = p.pos();
    match p.kind_at(at) {
        EXTENSION_KW => declaration_at(p, at + 1),
        ATOMIC_KW | TYPEOF_KW | TYPEOF_UNQUAL_KW => true,
        _ => declaration_at(p, at),
    }
}

fn declaration_at(p: &P<'_, '_>, at: usize) -> bool {
    let kind = p.kind_at(at);
    if SPECIFIER_START.contains(kind) {
        return true;
    }
    if kind == L_BRACK && p.kind_at(at + 1) == L_BRACK {
        // An attribute, then a declaration or a statement.
        return p.closer(at).is_some_and(|closer| declaration_at(p, closer + 1));
    }
    kind == IDENT && ident_starts_declaration(p, at)
}

/// Whether a declaration starts with the name at `at`, see the module documentation.
pub(super) fn ident_starts_declaration(p: &P<'_, '_>, at: usize) -> bool {
    let next = p.kind_at(at + 1);
    if is_type_name(p, at) {
        return match next {
            L_PAREN => {
                matches!(p.kind_at(at + 2), STAR)
                    || p.kind_at(at + 2) == IDENT && p.kind_at(at + 3) == R_PAREN
            }
            IDENT | STAR => true,
            _ => SPECIFIER_START.contains(next) || next == L_BRACK && p.kind_at(at + 2) == L_BRACK,
        };
    }
    match next {
        // Not a macro statement before a label, or before a call on the next line.
        // Not a macro statement on a line of its own before the next statement.
        IDENT => p.kind_at(at + 2) != COLON && !p.newline_before(at + 1),
        STAR => pointer_declarator_ahead(p, at + 1),
        L_PAREN => {
            let Some(closer) = p.closer(at + 1) else { return false };
            if p.newline_before(closer + 1) {
                // A loop macro and its body on the next line.
                return false;
            }
            match p.kind_at(closer + 1) {
                IDENT => matches!(p.kind_at(closer + 2), SEMICOLON | EQ | COMMA | L_BRACK),
                STAR => pointer_declarator_ahead(p, closer + 1),
                // A macro that declares, with an initializer, as in
                // `DECLARE_BITMAP(map, N) = { 0 };`.
                EQ => p.kind_at(closer + 2) == L_BRACE,
                _ => false,
            }
        }
        _ => {
            TYPE_KEYWORDS.contains(next)
                || QUALIFIERS.contains(next)
                || matches!(next, STRUCT_KW | UNION_KW | ENUM_KW | ATTRIBUTE_KW)
        }
    }
}

/// Whether stars from `at` on, possibly with qualifiers, lead to a name followed by what
/// ends a declarator: `;`, `=`, `,`, `[` or an attribute.
fn pointer_declarator_ahead(p: &P<'_, '_>, mut at: usize) -> bool {
    while p.kind_at(at) == STAR || QUALIFIERS.contains(p.kind_at(at)) {
        at += 1;
    }
    p.kind_at(at) == IDENT
        && (matches!(p.kind_at(at + 1), SEMICOLON | EQ | COMMA | L_BRACK | ATTRIBUTE_KW | ASM_KW)
            || p.kind_at(at + 1) == IDENT && looks_like_attribute(p, at + 1))
}

/// Whether a type name in parentheses starts at the `(` at `open`, for `sizeof`,
/// `alignof`, `typeof`, casts and compound literals. `operand_follows` asks, for `(T)`
/// with `T` not known as a type, that an operand follows that could not continue an
/// expression, as for casts.
pub(super) fn type_in_parens(p: &P<'_, '_>, open: usize, operand_follows: bool) -> bool {
    let first = p.kind_at(open + 1);
    if TYPE_START.contains(first) || matches!(first, STATIC_KW | REGISTER_KW | CONSTEXPR_KW | THREAD_LOCAL_KW)
    {
        return true;
    }
    if first != IDENT {
        return false;
    }
    let Some(closer) = p.closer(open) else { return false };
    let second = p.kind_at(open + 2);
    match second {
        _ if TYPE_KEYWORDS.contains(second) || QUALIFIERS.contains(second) => {
            only_type_tokens(p, open + 2, closer)
        }
        STRUCT_KW | UNION_KW | ENUM_KW => looks_like_attribute(p, open + 1),
        R_PAREN => {
            let after = p.kind_at(closer + 1);
            if !operand_follows {
                return is_type_name(p, open + 1);
            }
            let operand_after_increment = matches!(after, PLUS2 | MINUS2)
                && matches!(p.kind_at(closer + 2), IDENT | L_PAREN | INT_LITERAL | FLOAT_LITERAL);
            after == L_BRACE
                || OPERAND_ONLY.contains(after)
                || is_type_name(p, open + 1) && OPERAND_OR_OPERATOR.contains(after)
                || operand_after_increment
                // A cast before another, as in `(i64)(int)n`.
                || after == L_PAREN && type_in_parens(p, closer + 1, false)
        }
        STAR | IDENT => only_type_tokens(p, open + 2, closer),
        L_PAREN => p.closer(open + 2).is_some_and(|inner| {
            if inner + 1 == closer {
                // A macro that makes a type, as in `(BS_VEC(int, 16)){}`.
                let after = p.kind_at(closer + 1);
                return operand_follows
                    && (after == L_BRACE || OPERAND_ONLY.contains(after) && after != IDENT);
            }
            only_type_tokens(p, inner + 1, closer)
        }),
        L_BRACK => is_type_name(p, open + 1),
        _ => false,
    }
}

/// Whether the tokens from `at` to `end` can only be the rest of a type name: stars,
/// names, qualifiers and type keywords, ending with a star or a name.
fn only_type_tokens(p: &P<'_, '_>, mut at: usize, end: usize) -> bool {
    let mut stars = false;
    while at < end {
        match p.kind_at(at) {
            STAR => stars = true,
            // A name after a star multiplies, as in `(a * b)`, unless it is a macro at the
            // end, as in `(u32 * __force)`.
            IDENT if stars => {
                if at + 1 != end || !p.text_at(at).starts_with(b"__") {
                    return false;
                }
            }
            IDENT => {}
            kind if QUALIFIERS.contains(kind) || TYPE_KEYWORDS.contains(kind) => {}
            // Parameters or a size in an abstract declarator, as in `(T *(*)(int))`.
            L_PAREN | L_BRACK if stars && abstract_group(p, at) => match p.closer(at) {
                Some(closer) if closer < end => at = closer,
                _ => return false,
            },
            _ => return false,
        }
        at += 1;
    }
    true
}

/// Whether the bracket at `at` can be part of an abstract declarator: `(*`, a parameter
/// list that starts with a type, `[]` or `[` and a number.
fn abstract_group(p: &P<'_, '_>, at: usize) -> bool {
    let next = p.kind_at(at + 1);
    if p.kind_at(at) == L_BRACK {
        return matches!(next, R_BRACK | INT_LITERAL);
    }
    if next == STAR {
        // `(*)`, `(**const)` and the like: an abstract declarator has no name.
        let Some(closer) = p.closer(at) else { return false };
        return (at + 1..closer)
            .all(|inner| p.kind_at(inner) == STAR || QUALIFIERS.contains(p.kind_at(inner)));
    }
    matches!(next, R_PAREN | DOT3) || TYPE_START.contains(next) || next == IDENT && is_type_name(p, at + 1)
}

/// Whether the argument of a call that starts at the current token is a type name:
/// a type keyword, or a name followed by stars and the end of the argument.
pub(super) fn type_argument_ahead(p: &P<'_, '_>) -> bool {
    let first = p.current();
    if TYPE_START.contains(first) {
        return true;
    }
    if first != IDENT {
        return false;
    }
    let mut at = p.pos() + 1;
    if p.kind_at(at) != STAR {
        return false;
    }
    while p.kind_at(at) == STAR || QUALIFIERS.contains(p.kind_at(at)) {
        at += 1;
    }
    matches!(p.kind_at(at), COMMA | R_PAREN)
}

/// Tokens that cannot start an expression, at the start of a macro argument.
const NOT_AN_OPERAND: TokenSet = TokenSet::new(&[
    COMMA,
    R_PAREN,
    SLASH,
    PERCENT,
    LT2,
    GT2,
    LT,
    GT,
    LT_EQ,
    GT_EQ,
    EQ2,
    NEQ,
    CARET,
    PIPE,
    PIPE2,
    QUESTION,
    COLON,
    EQ,
    STAR_EQ,
    SLASH_EQ,
    PERCENT_EQ,
    PLUS_EQ,
    MINUS_EQ,
    LT2_EQ,
    GT2_EQ,
    AMP_EQ,
    CARET_EQ,
    PIPE_EQ,
    DOT,
    ARROW,
    R_BRACK,
    R_BRACE,
    L_BRACE,
    SEMICOLON,
    HASH,
    HASH2,
    RETURN_KW,
    IF_KW,
    ELSE_KW,
    WHILE_KW,
    FOR_KW,
    DO_KW,
    SWITCH_KW,
    CASE_KW,
    DEFAULT_KW,
    BREAK_KW,
    CONTINUE_KW,
    GOTO_KW,
    TYPEDEF_KW,
    EXTERN_KW,
    STATIC_KW,
    REGISTER_KW,
    AUTO_KW,
    INLINE_KW,
]);

/// Tokens that cannot end an expression.
const NOT_AN_END: TokenSet = TokenSet::new(&[
    SLASH, PERCENT, LT2, GT2, LT, GT, LT_EQ, GT_EQ, EQ2, NEQ, CARET, PIPE, PIPE2, AMP2, QUESTION, COLON, EQ,
    STAR_EQ, SLASH_EQ, PERCENT_EQ, PLUS_EQ, MINUS_EQ, LT2_EQ, GT2_EQ, AMP_EQ, CARET_EQ, PIPE_EQ, DOT, ARROW,
    PLUS, MINUS, STAR, AMP, TILDE, BANG, COMMA,
]);

/// What the argument of a macro call that starts at the current token can be.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Argument {
    /// Not an expression nor a type: it is empty, starts with what cannot start an
    /// expression, or holds a `;`, a brace or a keyword of a statement outside brackets.
    Raw,
    /// Not an expression: it ends with what cannot end one, or has two operands in a row.
    NotAnExpression,
    /// An expression or a type, as far as can be seen.
    Plain,
}

/// The shape of the argument of a macro call that starts at the current token.
pub(super) fn argument_ahead(p: &P<'_, '_>) -> Argument {
    const OPERAND_END: TokenSet = TokenSet::new(&[IDENT, INT_LITERAL, FLOAT_LITERAL, CHAR_LITERAL, R_BRACK]);
    const OPERAND_WORD: TokenSet = TokenSet::new(&[IDENT, INT_LITERAL, FLOAT_LITERAL, CHAR_LITERAL]);
    let mut at = p.pos();
    let first = p.kind_at(at);
    if NOT_AN_OPERAND.contains(first) {
        return Argument::Raw;
    }
    // A keyword alone, as in `FUNCTION(typeof, 1)`, other than a type.
    if KEYWORDS.contains(first)
        && !TYPE_KEYWORDS.contains(first)
        && !QUALIFIERS.contains(first)
        && !matches!(first, TRUE_KW | FALSE_KW | NULLPTR_KW)
        && matches!(p.kind_at(at + 1), COMMA | R_PAREN)
    {
        return Argument::Raw;
    }
    let typed = TYPE_START.contains(first);
    let mut last = SyntaxKind::EOF;
    let mut adjacent = false;
    loop {
        let mut kind = p.kind_at(at);
        match kind {
            COMMA | R_PAREN => break,
            L_PAREN | L_BRACK => match p.closer(at) {
                Some(closer) => {
                    at = closer;
                    kind = p.kind_at(closer);
                }
                None => return Argument::Plain,
            },
            // A compound literal, as in `(struct point){0, 0}`.
            L_BRACE if last == R_PAREN => match p.closer(at) {
                Some(closer) => {
                    at = closer;
                    kind = p.kind_at(closer);
                }
                None => return Argument::Raw,
            },
            SEMICOLON | L_BRACE | R_BRACE | R_BRACK | HASH | HASH2 | RETURN_KW | IF_KW | ELSE_KW
            | WHILE_KW | FOR_KW | DO_KW | SWITCH_KW | CASE_KW | BREAK_KW | CONTINUE_KW | GOTO_KW
            | TYPEDEF_KW => {
                return Argument::Raw;
            }
            _ if kind == SyntaxKind::EOF => return Argument::Plain,
            // A type does not assign, as in `TESTONLY(int x = )`.
            EQ if typed => return Argument::Raw,
            _ if OPERAND_END.contains(last) && OPERAND_WORD.contains(kind) => adjacent = true,
            _ => {}
        }
        last = kind;
        at += 1;
    }
    if adjacent || NOT_AN_END.contains(last) { Argument::NotAnExpression } else { Argument::Plain }
}

/// Whether a parameter declaration could start at the current token: up to the next `,`
/// or `)`, there are only names, keywords, stars and brackets, and the first is a name, a
/// specifier, an attribute or `...`.
pub(super) fn param_ahead(p: &P<'_, '_>) -> bool {
    let mut at = p.pos();
    let first = p.kind_at(at);
    let second = p.kind_at(at + 1);
    let starts = match first {
        IDENT => {
            matches!(second, IDENT | STAR | COMMA | R_PAREN) || second == L_PAREN && p.kind_at(at + 2) == STAR
        }
        L_BRACK => second == L_BRACK,
        _ => first == DOT3 || SPECIFIER_START.contains(first),
    };
    if !starts {
        return false;
    }
    loop {
        match p.kind_at(at) {
            COMMA | R_PAREN => return true,
            L_PAREN | L_BRACK => match p.closer(at) {
                Some(closer) => at = closer,
                None => return false,
            },
            IDENT | STAR | DOT3 => {}
            kind if KEYWORDS.contains(kind) => {}
            _ => return false,
        }
        at += 1;
    }
}

/// Whether the argument at the current token, which starts with a type keyword, ends with
/// a declared name, as in the macro argument `struct node *this`.
pub(super) fn declaration_argument(p: &P<'_, '_>) -> bool {
    let start = p.pos();
    let mut at = start;
    loop {
        let kind = p.kind_at(at);
        match kind {
            COMMA | R_PAREN | L_PAREN | L_BRACK => return false,
            _ if kind == SyntaxKind::EOF => return false,
            _ => {}
        }
        at += 1;
        if matches!(p.kind_at(at), COMMA | R_PAREN) {
            let before = p.kind_at(at - 2);
            return kind == IDENT
                && at - start >= 2
                && (before == STAR || before == IDENT || TYPE_KEYWORDS.contains(before));
        }
    }
}
