//! Names: qualified names, template arguments, operator, destructor and conversion names,
//! and the decision whether `<` after a name opens template arguments.
//!
//! **Which `>` closes a `<`.** Before parsing, [`match_angles`] pairs every `<` that
//! follows a name, `template` or a named cast with the first `>` at the same bracket level
//! that is not taken by a `<` opened after it, as if all of them were brackets. A `;` or
//! `}` at that level, a `{` that does not follow a name or a `>`, or the end of the
//! enclosing bracket, gives up the `<` that are open there. The pass also notes whether
//! operators that read only as expressions stand between them at the same level: `&&`
//! (unless a `>` or `,` follows it, as in `T&&>`), `||`, `==`, `!=`, `<=`, `>=`, `?` and
//! the assignments. So each `<` is looked at once, and the decisions below take constant
//! time.
//!
//! **Whether a `<` opens template arguments,** see [`template_args_at`]: it never does
//! without a matching `>`. Otherwise it does if the name before it was declared as a
//! template in the file, or is a common template of the standard library, LLVM, Abseil or
//! Folly. Where only a type can stand, in specifiers, after `typename`, in base classes and
//! in template arguments that are types, it does. A name declared as a value in the file
//! compares. Otherwise the shape decides: it opens template arguments unless operators that
//! read only as expressions stand between `<` and `>`, and the token after the `>` can
//! follow template arguments but not an operand of a comparison: `(`, `)`, `::`, `{`, `}`,
//! `[`, `]`, `;`, `,`, `.`, `->`, `...`, `:`, `>`, `&`, `&&`, `*`, `||`, `=`, `==`, `!=`,
//! `?`, a name or a keyword. A type keyword right after the `<`, as in `promise<void>`,
//! also makes template arguments, and a name declared as a value is still a template when
//! it is qualified or `(` or `::` follows the `>`, as in `Op<0>()`.

use tx0_syntax::SyntaxKind;

use super::{Done, P, exprs, lookahead, types};
use crate::kind::*;

/// Flag in [`P::angles`]: expression operators stand between the `<` and its `>`.
const STRONG: u32 = 1 << 31;

/// No `>` closes this `<`.
const NONE: u32 = u32::MAX;

/// Type names common enough in C and C++ code to know without their declaration.
pub(super) const KNOWN_TYPES: [&[u8]; 30] = [
    b"FILE",
    b"va_list",
    b"__builtin_va_list",
    b"size_t",
    b"ssize_t",
    b"ptrdiff_t",
    b"intptr_t",
    b"uintptr_t",
    b"int8_t",
    b"int16_t",
    b"int32_t",
    b"int64_t",
    b"uint8_t",
    b"uint16_t",
    b"uint32_t",
    b"uint64_t",
    b"string",
    b"string_view",
    b"wstring",
    b"nullptr_t",
    b"byte",
    b"exception",
    b"ostream",
    b"istream",
    b"StringRef",
    b"Twine",
    b"raw_ostream",
    b"uint128",
    b"int128",
    b"fbstring",
];

/// Templates common enough to know without their declaration.
pub(super) const KNOWN_TEMPLATES: [&[u8]; 92] = [
    // The standard library.
    b"vector",
    b"map",
    b"unordered_map",
    b"set",
    b"unordered_set",
    b"multimap",
    b"multiset",
    b"list",
    b"deque",
    b"array",
    b"basic_string",
    b"basic_string_view",
    b"pair",
    b"tuple",
    b"optional",
    b"variant",
    b"unique_ptr",
    b"shared_ptr",
    b"weak_ptr",
    b"function",
    b"span",
    b"initializer_list",
    b"atomic",
    b"enable_if",
    b"enable_if_t",
    b"conditional",
    b"conditional_t",
    b"is_same",
    b"is_same_v",
    b"decay_t",
    b"remove_reference_t",
    b"remove_cv_t",
    b"remove_cvref_t",
    b"numeric_limits",
    b"hash",
    b"less",
    b"greater",
    b"equal_to",
    b"allocator",
    b"char_traits",
    b"iterator_traits",
    b"integral_constant",
    b"make_unique",
    b"make_shared",
    b"static_pointer_cast",
    b"dynamic_pointer_cast",
    b"get",
    b"declval",
    b"forward",
    b"bitset",
    b"queue",
    b"stack",
    b"priority_queue",
    b"lock_guard",
    b"unique_lock",
    b"scoped_lock",
    b"reference_wrapper",
    b"basic_ostream",
    b"basic_istream",
    b"duration",
    b"duration_cast",
    b"time_point",
    b"ratio",
    b"bit_cast",
    b"is_base_of",
    b"is_convertible",
    b"index_sequence",
    b"make_index_sequence",
    b"in_place_type",
    b"holds_alternative",
    b"any_cast",
    // LLVM.
    b"SmallVector",
    b"SmallVectorImpl",
    b"DenseMap",
    b"DenseSet",
    b"ArrayRef",
    b"MutableArrayRef",
    b"Expected",
    b"SmallPtrSet",
    b"StringMap",
    b"cast",
    b"dyn_cast",
    b"isa",
    b"cast_or_null",
    b"dyn_cast_or_null",
    b"iterator_range",
    b"function_ref",
    // Abseil and Folly.
    b"StatusOr",
    b"flat_hash_map",
    b"flat_hash_set",
    b"InlinedVector",
    b"Future",
];

/// Concepts of the standard library, which constrain template parameters.
pub(super) const KNOWN_CONCEPTS: [&[u8]; 14] = [
    b"integral",
    b"signed_integral",
    b"unsigned_integral",
    b"floating_point",
    b"same_as",
    b"derived_from",
    b"convertible_to",
    b"invocable",
    b"predicate",
    b"range",
    b"input_range",
    b"forward_range",
    b"input_iterator",
    b"copyable",
];

/// Pairs each `<` among `kinds` with the `>` that would close it as template arguments,
/// see the module documentation. The result has an entry per token: for a `<`, the index
/// of its `>`, with [`STRONG`] set if expression operators stand between them, and
/// [`NONE`] otherwise.
pub(super) fn match_angles(kinds: &[SyntaxKind]) -> Vec<u32> {
    let mut out = vec![NONE; kinds.len()];
    // Open `<`: their index, bracket depth and whether expression operators followed.
    let mut open: Vec<(u32, u32, bool)> = Vec::new();
    let mut depth = 0u32;
    let mut previous = SyntaxKind::EOF;
    for (index, &kind) in kinds.iter().enumerate() {
        let drop_level = |open: &mut Vec<(u32, u32, bool)>, depth: u32| {
            while open.last().is_some_and(|entry| entry.1 == depth) {
                open.pop();
            }
        };
        match kind {
            // Template arguments follow a name, `template` or a named cast; `operator<`
            // and `a() < b` compare.
            LT if matches!(previous, IDENT | TEMPLATE_KW | CAST_KW) => {
                open.push((index_u32(index), depth, false));
            }
            GT if previous != OPERATOR_KW && !(previous == GT && is_operator_shift(kinds, index)) => {
                if let Some(&(lt, level, strong)) = open.last()
                    && level == depth
                {
                    open.pop();
                    out[lt as usize] = index_u32(index) | if strong { STRONG } else { 0 };
                }
            }
            L_PAREN | L_BRACK => depth += 1,
            L_BRACE => {
                // A braced initializer after a type in template arguments, as in
                // `X<is_same<T, U>{}>`, leaves the arguments open.
                if !matches!(previous, GT | IDENT) {
                    drop_level(&mut open, depth);
                }
                depth += 1;
            }
            R_PAREN | R_BRACK | R_BRACE => {
                drop_level(&mut open, depth);
                depth = depth.saturating_sub(1);
            }
            SEMICOLON => drop_level(&mut open, depth),
            // A reference, as in `T&&>`, rather than a conjunction.
            AMP2 if matches!(kinds.get(index + 1), Some(&(GT | COMMA | DOT3 | R_PAREN))) => {}
            AMP2 | PIPE2 | EQ2 | NEQ | LT_EQ | GT_EQ | QUESTION | EQ | STAR_EQ | SLASH_EQ | PERCENT_EQ
            | PLUS_EQ | MINUS_EQ | LT2_EQ | AMP_EQ | CARET_EQ | PIPE_EQ => {
                if let Some(entry) = open.last_mut()
                    && entry.1 == depth
                {
                    entry.2 = true;
                }
            }
            _ => {}
        }
        previous = kind;
    }
    out
}

/// Whether the `>` at `index`, after another `>`, is the second half of `operator>>`.
fn is_operator_shift(kinds: &[SyntaxKind], index: usize) -> bool {
    index >= 2 && kinds[index - 2] == OPERATOR_KW
}

#[allow(clippy::cast_possible_truncation)]
fn index_u32(index: usize) -> u32 {
    // The lexer limits the text, and with it the token count, to 32 bits.
    index as u32
}

/// Where a name stands, for the decision on `<`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Ctx {
    /// Only a type can stand here.
    Type,
    /// An expression, or a declaration whose shape is not yet known.
    Expr,
}

impl P<'_, '_> {
    /// The `>` that closes the `<` at `lt` as template arguments, if one does, and whether
    /// expression operators stand between them.
    pub(super) fn angle(&self, lt: usize) -> Option<(usize, bool)> {
        let entry = self.angles.get(lt).copied().unwrap_or(NONE);
        (entry != NONE).then_some(((entry & !STRONG) as usize, entry & STRONG != 0))
    }
}

/// Whether the `<` after the name at `name` opens template arguments, see the module
/// documentation. Returns the index of the closing `>` if it does.
pub(super) fn template_args_at(p: &P<'_, '_>, name: usize, ctx: Ctx) -> Option<usize> {
    let lt = name + 1;
    if p.kind_at(lt) != LT {
        return None;
    }
    let (closer, strong) = p.angle(lt)?;
    let text = p.text_at(name);
    if p.kind_at(name) != IDENT || p.templates.contains(text) || ctx == Ctx::Type {
        return Some(closer);
    }
    // A comparison has no type keyword as its right operand, as in `promise<void>`.
    let first = p.kind_at(lt + 1);
    if !strong && (lookahead::TYPE_START.contains(first) && first != DECLTYPE_KW || first == GT) {
        return Some(closer);
    }
    // A variable is not named with a qualifier, as in `std::promise<int>` or
    // `std::bool_constant<A && B>`, and a comparison is not followed by `(` or `::`, as
    // in `Op<0>()`.
    let qualified = name > 0 && p.kind_at(name - 1) == COLON2;
    if strong && !qualified {
        return None;
    }
    let after = p.kind_at(closer + 1);
    if lookahead::is_value(p, name) && !qualified && !matches!(after, L_PAREN | COLON2) {
        return None;
    }
    let follows = matches!(
        after,
        L_PAREN
            | R_PAREN
            | COLON2
            | L_BRACE
            | R_BRACE
            | L_BRACK
            | R_BRACK
            | SEMICOLON
            | COMMA
            | DOT
            | ARROW
            | DOT3
            | COLON
            | GT
            | AMP
            | AMP2
            | STAR
            | PIPE2
            | EQ
            | EQ2
            | NEQ
            | QUESTION
            | IDENT
    ) || KEYWORDS.contains(after);
    follows.then_some(closer)
}

/// What a scan over a name found.
#[derive(Clone, Copy, Debug)]
pub(super) struct Scan {
    /// The token after the name.
    pub(super) end: usize,
    /// The last identifier of the name.
    pub(super) last: usize,
    /// The name has more than one segment, or starts with `::`.
    pub(super) qualified: bool,
    /// The last segment has template arguments.
    pub(super) template: bool,
    /// The identifier of the segment before the last, for `A::A`.
    pub(super) previous: Option<usize>,
}

/// Scans the name that starts at `at`: `::`, identifiers with template arguments joined by
/// `::`, and `decltype(...)` as the first segment. The scan stops before a `::` that is
/// followed by `~`, `operator` or `*`. Returns `None` if no name starts there.
pub(super) fn scan_name(p: &P<'_, '_>, mut at: usize, ctx: Ctx) -> Option<Scan> {
    let mut qualified = false;
    if p.kind_at(at) == COLON2 {
        qualified = true;
        at += 1;
    }
    let mut scan = Scan { end: at, last: at, qualified, template: false, previous: None };
    let mut segments = 0;
    loop {
        match p.kind_at(at) {
            IDENT => {
                scan.previous = (segments > 0).then_some(scan.last);
                scan.last = at;
                at += 1;
                scan.template = false;
                if let Some(closer) = template_args_at(p, at - 1, ctx) {
                    at = closer + 1;
                    scan.template = true;
                }
            }
            DECLTYPE_KW if segments == 0 && p.kind_at(at + 1) == L_PAREN => {
                at = p.closer(at + 1)? + 1;
                scan.last = at - 1;
                if p.kind_at(at) != COLON2 {
                    return None;
                }
            }
            _ => return None,
        }
        segments += 1;
        if p.kind_at(at) == COLON2 {
            match p.kind_at(at + 1) {
                IDENT => {
                    scan.qualified = true;
                    at += 1;
                    continue;
                }
                TEMPLATE_KW if p.kind_at(at + 2) == IDENT => {
                    scan.qualified = true;
                    at += 2;
                    continue;
                }
                _ => {}
            }
        }
        break;
    }
    scan.end = at;
    Some(scan)
}

/// How the last segment of a name is made.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Last {
    /// A name used in an expression: `NAME_REF`, and `~T` and operator names allowed.
    Ref,
    /// A declared name: `NAME`, and `~T`, operator and conversion names allowed.
    Declared,
    /// A type: `NAME_REF` only.
    Type,
}

/// Parses a name at the current token, see [`scan_name`], as a `NAME_REF` or `NAME`, a
/// `TEMPLATE_ID` or a `QUALIFIED_NAME`. With `last` other than [`Last::Type`], the last
/// segment may also be a destructor or operator name, and a conversion name for declared
/// names. Returns the node, or `None` if no name starts at the current token.
pub(super) fn name(p: &mut P<'_, '_>, ctx: Ctx, last: Last) -> Option<Done> {
    let m = p.start();
    let mut segments = 0;
    let mut qualified = p.eat(COLON2);
    let mut done = None;
    loop {
        if segments > 0 && p.at(TEMPLATE_KW) && p.nth_at(1, IDENT) {
            p.bump();
        }
        let segment = match p.current() {
            IDENT => {
                let at = p.pos();
                let args = template_args_at(p, at, ctx);
                let after = args.map_or(at + 1, |closer| closer + 1);
                let is_last = p.kind_at(after) != COLON2
                    || !matches!(p.kind_at(after + 1), IDENT | TEMPLATE_KW | TILDE | OPERATOR_KW);
                let kind = if last == Last::Declared && is_last { NAME } else { NAME_REF };
                let name = p.bump_node(kind);
                if let Some(closer) = args {
                    if ctx == Ctx::Type {
                        p.add_template(at);
                    }
                    let id = name.precede(p);
                    template_args(p, closer);
                    Some(id.complete(p, TEMPLATE_ID))
                } else {
                    Some(name)
                }
            }
            DECLTYPE_KW if segments == 0 => Some(types::decltype_spec(p)),
            TILDE if last != Last::Type && matches!(p.nth(1), IDENT | DECLTYPE_KW) => {
                Some(destructor_name(p))
            }
            OPERATOR_KW if last != Last::Type => Some(operator_name(p, last == Last::Declared)),
            _ => None,
        };
        let Some(segment) = segment else {
            if segments == 0 && !qualified {
                m.abandon(p);
                return None;
            }
            p.error("name expected");
            break;
        };
        done = Some(segment);
        segments += 1;
        let continues = p.at(COLON2)
            && match p.nth(1) {
                IDENT | TEMPLATE_KW => true,
                TILDE | OPERATOR_KW => last != Last::Type,
                _ => false,
            };
        if segment.kind() != DESTRUCTOR_NAME
            && segment.kind() != OPERATOR_NAME
            && segment.kind() != CONVERSION_NAME
            && continues
        {
            p.bump();
            qualified = true;
        } else {
            break;
        }
    }
    if qualified {
        Some(m.complete(p, QUALIFIED_NAME))
    } else {
        m.abandon(p);
        done
    }
}

/// `~` and a class name or `decltype(...)`.
fn destructor_name(p: &mut P<'_, '_>) -> Done {
    let m = p.start();
    p.bump();
    if p.at(DECLTYPE_KW) {
        types::decltype_spec(p);
    } else {
        p.bump();
    }
    m.complete(p, DESTRUCTOR_NAME)
}

/// Operators that `operator` can name, by their first token.
const OVERLOADABLE: tx0_syntax::TokenSet = tx0_syntax::TokenSet::new(&[
    PLUS,
    MINUS,
    STAR,
    SLASH,
    PERCENT,
    CARET,
    AMP,
    PIPE,
    TILDE,
    BANG,
    EQ,
    LT,
    GT,
    PLUS_EQ,
    MINUS_EQ,
    STAR_EQ,
    SLASH_EQ,
    PERCENT_EQ,
    CARET_EQ,
    AMP_EQ,
    PIPE_EQ,
    LT2,
    LT2_EQ,
    EQ2,
    NEQ,
    LT_EQ,
    GT_EQ,
    SPACESHIP,
    AMP2,
    PIPE2,
    PLUS2,
    MINUS2,
    COMMA,
    ARROW_STAR,
    ARROW,
    CO_AWAIT_KW,
]);

/// `operator` and what it names: an operator, `()`, `[]`, `new`, `delete`, a literal
/// suffix, or with `conversion`, a type.
pub(super) fn operator_name(p: &mut P<'_, '_>, conversion: bool) -> Done {
    let m = p.start();
    p.bump();
    let kind = match p.current() {
        GT => {
            p.bump();
            // `operator>>` and `operator>>=`.
            if p.joined(p.pos()) && matches!(p.current(), GT | GT_EQ) {
                p.bump();
            }
            OPERATOR_NAME
        }
        L_PAREN if p.nth_at(1, R_PAREN) => {
            p.bump_n(2);
            OPERATOR_NAME
        }
        L_BRACK if p.nth_at(1, R_BRACK) => {
            p.bump_n(2);
            OPERATOR_NAME
        }
        NEW_KW | DELETE_KW => {
            p.bump();
            if p.at(L_BRACK) && p.nth_at(1, R_BRACK) {
                p.bump_n(2);
            }
            OPERATOR_NAME
        }
        STRING_LITERAL => {
            p.bump();
            if p.at(IDENT) {
                p.bump();
            }
            OPERATOR_NAME
        }
        kind if OVERLOADABLE.contains(kind) => {
            p.bump();
            OPERATOR_NAME
        }
        _ if conversion || lookahead::TYPE_START.contains(p.current()) || p.at(IDENT) || p.at(COLON2) => {
            types::conversion_type(p);
            CONVERSION_NAME
        }
        _ => {
            p.error("operator expected");
            OPERATOR_NAME
        }
    };
    m.complete(p, kind)
}

/// Template arguments from the current `<` to the `>` at `closer`, which the decision
/// found. Tokens the arguments leave before it become an ERROR node.
pub(super) fn template_args(p: &mut P<'_, '_>, closer: usize) {
    let m = p.start();
    p.bump();
    let saved = std::mem::replace(&mut p.no_gt, true);
    if p.enter() {
        while p.pos() < closer && !p.at_eof() {
            let before = p.pos();
            template_arg(p);
            if p.at(DOT3) {
                p.bump();
            }
            if !p.eat(COMMA) {
                if p.pos() == before {
                    p.error("template argument expected");
                }
                break;
            }
        }
        p.leave();
    }
    p.no_gt = saved;
    if p.pos() < closer {
        p.error("`>` expected");
        let error = p.start();
        while p.pos() < closer && !p.at_eof() {
            p.bump();
        }
        error.complete(p, SyntaxKind::ERROR);
    }
    p.expect(GT);
    m.complete(p, TEMPLATE_ARGS);
}

/// One template argument: a type or an expression.
fn template_arg(p: &mut P<'_, '_>) {
    if lookahead::type_argument_ahead(p, true) {
        types::type_name(p);
    } else if exprs::assign_expr(p).is_none() {
        p.error("template argument expected");
    }
}
