//! Token, trivia and node kinds of Rust.
//!
//! Node shapes, in a notation close to that of the Rust reference. Declared names are
//! `NAME` nodes around an identifier; names used in code are paths. A path is one `PATH`
//! node whose children are the tokens of its segments (identifiers, `self`, `super`,
//! `crate`, `Self`, `::`) and the nodes of their generic arguments, so that `a::b::<T>`
//! is `PATH(IDENT '::' IDENT '::' GENERIC_ARGS)`. The lexer emits every `>` alone; the
//! parser takes `>` and `>`, `=` that touch as one operator, so that `>>`, `>=` and `>>=`
//! are two or three tokens in a binary expression and `Vec<Vec<u8>>` closes two lists.
//!
//! Macro invocations keep their input as a `TOKEN_TREE`, nested trees for nested brackets,
//! except for the standard macros whose input is a list of expressions (`vec!`, the
//! `format!` family, the `assert!` family, `dbg!`, `panic!` and a few more), where the
//! input is parsed into `MACRO_ARGS` when its top level holds nothing an expression list
//! cannot.
//!
//! ```text
//! SOURCE_FILE      = [SHEBANG] INNER_ATTR* Item* EOF
//! ATTR             = '#' ['!'] '[' ['unsafe' '('] PATH [TOKEN_TREE | '=' Expr] [')'] ']'
//! FN               = ATTR* [VISIBILITY] Modifiers 'fn' NAME [GENERIC_PARAMS] PARAM_LIST
//!                    [RET_TYPE] [WHERE_CLAUSE] (BLOCK | ';')
//! STRUCT           = ATTR* [VISIBILITY] 'struct' NAME [GENERIC_PARAMS] [WHERE_CLAUSE]
//!                    (RECORD_FIELD_LIST | TUPLE_FIELD_LIST [WHERE_CLAUSE] ';' | ';')
//! ENUM             = ATTR* [VISIBILITY] 'enum' NAME [GENERIC_PARAMS] [WHERE_CLAUSE] VARIANT_LIST
//! VARIANT          = ATTR* [VISIBILITY] NAME [RECORD_FIELD_LIST | TUPLE_FIELD_LIST] ['=' Expr]
//! TRAIT            = ATTR* [VISIBILITY] ['unsafe'] ['auto'] 'trait' NAME [GENERIC_PARAMS]
//!                    [':' TYPE_BOUND_LIST] [WHERE_CLAUSE] (ASSOC_ITEM_LIST | '=' ... ';')
//! IMPL             = ATTR* ['unsafe'] 'impl' [GENERIC_PARAMS] ['!'] Type ['for' Type]
//!                    [WHERE_CLAUSE] ASSOC_ITEM_LIST
//! MACRO_CALL       = PATH '!' [NAME] (TOKEN_TREE | MACRO_ARGS) [';']
//! MACRO_RULES      = ATTR* 'macro_rules' '!' NAME TOKEN_TREE [';']
//! USE              = ATTR* [VISIBILITY] 'use' USE_TREE ';'
//! USE_TREE         = [PATH '::'] ('*' | USE_TREE_LIST) | PATH ['as' (NAME | '_')]
//! PARAM_LIST       = '(' [SELF_PARAM] PARAM,* ')'      PARAM = ATTR* [Pat ':'] Type | '...'
//! GENERIC_PARAMS   = '<' (LIFETIME_PARAM | TYPE_PARAM | CONST_PARAM),* '>'
//! WHERE_PRED       = [FOR_BINDER] (LIFETIME | Type) ':' [TYPE_BOUND_LIST]
//! BLOCK            = '{' INNER_ATTR* Stmt* [Expr] '}'
//! LET_STMT         = ATTR* 'let' Pat [':' Type] ['=' Expr [LET_ELSE]] ';'
//! EXPR_STMT        = ATTR* Expr [';']
//! BLOCK_EXPR       = [LABEL] ('unsafe' | 'async' ['move'] | 'const' | 'try' | 'gen') BLOCK
//!                  | LABEL BLOCK
//! IF_EXPR          = 'if' Cond BLOCK ['else' (IF_EXPR | BLOCK)]     Cond = Expr with LET_EXPR
//! MATCH_ARM        = ATTR* Pat [MATCH_GUARD] '=>' Expr [',']
//! METHOD_CALL_EXPR = Expr '.' IDENT [GENERIC_ARGS] ARG_LIST
//! FIELD_EXPR       = Expr '.' (IDENT | INT)
//! CLOSURE_EXPR     = [FOR_BINDER] ['const'] ['static'] ['async'] ['move']
//!                    (CLOSURE_PARAMS | '||') [RET_TYPE] Expr
//! RECORD_EXPR      = PATH RECORD_EXPR_FIELD_LIST
//! ```

use tx0_syntax::{SyntaxKind, TokenSet};

tx0_syntax::kinds! {
    names: KIND_NAMES, descriptions: KIND_DESCRIPTIONS;

    WHITESPACE: "whitespace",
    LINE_COMMENT: "comment",
    BLOCK_COMMENT: "comment",
    DOC_COMMENT: "doc comment",
    SHEBANG: "shebang line",

    IDENT: "identifier",
    LIFETIME: "lifetime",
    INT: "integer literal",
    FLOAT: "floating-point literal",
    CHAR: "character literal",
    BYTE: "byte literal",
    STRING: "string literal",
    RAW_STRING: "raw string literal",
    BYTE_STRING: "byte string literal",
    RAW_BYTE_STRING: "raw byte string literal",
    C_STRING: "C string literal",
    RAW_C_STRING: "raw C string literal",

    AS_KW: "`as`",
    ASYNC_KW: "`async`",
    AWAIT_KW: "`await`",
    BREAK_KW: "`break`",
    CONST_KW: "`const`",
    CONTINUE_KW: "`continue`",
    CRATE_KW: "`crate`",
    DYN_KW: "`dyn`",
    ELSE_KW: "`else`",
    ENUM_KW: "`enum`",
    EXTERN_KW: "`extern`",
    FALSE_KW: "`false`",
    FN_KW: "`fn`",
    FOR_KW: "`for`",
    IF_KW: "`if`",
    IMPL_KW: "`impl`",
    IN_KW: "`in`",
    LET_KW: "`let`",
    LOOP_KW: "`loop`",
    MATCH_KW: "`match`",
    MOD_KW: "`mod`",
    MOVE_KW: "`move`",
    MUT_KW: "`mut`",
    PUB_KW: "`pub`",
    REF_KW: "`ref`",
    RETURN_KW: "`return`",
    SELF_KW: "`self`",
    SELF_TYPE_KW: "`Self`",
    STATIC_KW: "`static`",
    STRUCT_KW: "`struct`",
    SUPER_KW: "`super`",
    TRAIT_KW: "`trait`",
    TRUE_KW: "`true`",
    TYPE_KW: "`type`",
    UNSAFE_KW: "`unsafe`",
    USE_KW: "`use`",
    WHERE_KW: "`where`",
    WHILE_KW: "`while`",

    SEMICOLON: "`;`",
    COMMA: "`,`",
    DOT: "`.`",
    L_PAREN: "`(`",
    R_PAREN: "`)`",
    L_BRACE: "`{`",
    R_BRACE: "`}`",
    L_BRACK: "`[`",
    R_BRACK: "`]`",
    AT: "`@`",
    POUND: "`#`",
    TILDE: "`~`",
    QUESTION: "`?`",
    COLON: "`:`",
    DOLLAR: "`$`",
    EQ: "`=`",
    BANG: "`!`",
    LT: "`<`",
    GT: "`>`",
    MINUS: "`-`",
    AMP: "`&`",
    PIPE: "`|`",
    PLUS: "`+`",
    STAR: "`*`",
    SLASH: "`/`",
    CARET: "`^`",
    PERCENT: "`%`",
    UNDERSCORE: "`_`",
    COLON2: "`::`",
    THIN_ARROW: "`->`",
    FAT_ARROW: "`=>`",
    EQ2: "`==`",
    NEQ: "`!=`",
    LT_EQ: "`<=`",
    AMP2: "`&&`",
    PIPE2: "`||`",
    PLUS_EQ: "`+=`",
    MINUS_EQ: "`-=`",
    STAR_EQ: "`*=`",
    SLASH_EQ: "`/=`",
    PERCENT_EQ: "`%=`",
    CARET_EQ: "`^=`",
    AMP_EQ: "`&=`",
    PIPE_EQ: "`|=`",
    SHL: "`<<`",
    SHL_EQ: "`<<=`",
    DOT2: "`..`",
    DOT3: "`...`",
    DOT2_EQ: "`..=`",

    SOURCE_FILE: "source file",
    ATTR: "attribute",
    INNER_ATTR: "inner attribute",
    VISIBILITY: "visibility",
    NAME: "name",
    PATH: "path",
    GENERIC_ARGS: "generic arguments",
    TYPE_ARG: "type argument",
    LIFETIME_ARG: "lifetime argument",
    CONST_ARG: "const argument",
    ASSOC_TYPE_ARG: "associated type binding",
    QUALIFIER: "qualified path prefix",
    PAREN_ARGS: "parenthesized arguments",
    TOKEN_TREE: "token tree",
    MACRO_ARGS: "macro arguments",
    ABI: "ABI",

    FN: "function",
    STRUCT: "struct",
    UNION: "union",
    ENUM: "enum",
    TRAIT: "trait",
    IMPL: "impl",
    TYPE_ALIAS: "type alias",
    CONST: "constant",
    STATIC: "static",
    MODULE: "module",
    USE: "use declaration",
    USE_TREE: "use tree",
    USE_TREE_LIST: "use tree list",
    EXTERN_CRATE: "extern crate",
    EXTERN_BLOCK: "extern block",
    MACRO_RULES: "macro_rules definition",
    MACRO_DEF: "macro definition",
    MACRO_CALL: "macro invocation",
    ITEM_LIST: "item list",
    ASSOC_ITEM_LIST: "associated item list",
    RECORD_FIELD_LIST: "record fields",
    RECORD_FIELD: "record field",
    TUPLE_FIELD_LIST: "tuple fields",
    TUPLE_FIELD: "tuple field",
    VARIANT_LIST: "variants",
    VARIANT: "variant",
    GENERIC_PARAMS: "generic parameters",
    LIFETIME_PARAM: "lifetime parameter",
    TYPE_PARAM: "type parameter",
    CONST_PARAM: "const parameter",
    WHERE_CLAUSE: "where clause",
    WHERE_PRED: "where predicate",
    FOR_BINDER: "higher-ranked binder",
    TYPE_BOUND_LIST: "bounds",
    TYPE_BOUND: "bound",
    PARAM_LIST: "parameters",
    SELF_PARAM: "self parameter",
    PARAM: "parameter",
    RET_TYPE: "return type",

    PATH_TYPE: "path type",
    REF_TYPE: "reference type",
    PTR_TYPE: "pointer type",
    SLICE_TYPE: "slice type",
    ARRAY_TYPE: "array type",
    TUPLE_TYPE: "tuple type",
    PAREN_TYPE: "parenthesized type",
    NEVER_TYPE: "never type",
    INFER_TYPE: "inferred type",
    FN_PTR_TYPE: "function pointer type",
    IMPL_TRAIT_TYPE: "impl trait type",
    DYN_TRAIT_TYPE: "trait object type",
    FOR_TYPE: "higher-ranked type",
    MACRO_TYPE: "macro type",

    IDENT_PAT: "binding pattern",
    WILDCARD_PAT: "wildcard pattern",
    REST_PAT: "rest pattern",
    LITERAL_PAT: "literal pattern",
    RANGE_PAT: "range pattern",
    REF_PAT: "reference pattern",
    TUPLE_PAT: "tuple pattern",
    SLICE_PAT: "slice pattern",
    PATH_PAT: "path pattern",
    TUPLE_STRUCT_PAT: "tuple struct pattern",
    RECORD_PAT: "record pattern",
    RECORD_PAT_FIELD_LIST: "record pattern fields",
    RECORD_PAT_FIELD: "record pattern field",
    OR_PAT: "or-pattern",
    PAREN_PAT: "parenthesized pattern",
    BOX_PAT: "box pattern",
    MACRO_PAT: "macro pattern",
    CONST_BLOCK_PAT: "const block pattern",

    LITERAL: "literal",
    PATH_EXPR: "path expression",
    PAREN_EXPR: "parenthesized expression",
    TUPLE_EXPR: "tuple expression",
    ARRAY_EXPR: "array expression",
    BLOCK: "block",
    BLOCK_EXPR: "block expression",
    LABEL: "label",
    IF_EXPR: "if expression",
    LET_EXPR: "let condition",
    WHILE_EXPR: "while loop",
    LOOP_EXPR: "loop",
    FOR_EXPR: "for loop",
    MATCH_EXPR: "match expression",
    MATCH_ARM_LIST: "match arms",
    MATCH_ARM: "match arm",
    MATCH_GUARD: "match guard",
    CALL_EXPR: "call",
    METHOD_CALL_EXPR: "method call",
    ARG_LIST: "arguments",
    FIELD_EXPR: "field access",
    INDEX_EXPR: "index expression",
    AWAIT_EXPR: "await expression",
    TRY_EXPR: "try expression",
    CAST_EXPR: "cast",
    REF_EXPR: "reference expression",
    PREFIX_EXPR: "prefix expression",
    BIN_EXPR: "binary expression",
    ASSIGN_EXPR: "assignment",
    RANGE_EXPR: "range expression",
    CLOSURE_EXPR: "closure",
    CLOSURE_PARAMS: "closure parameters",
    RETURN_EXPR: "return expression",
    BREAK_EXPR: "break expression",
    CONTINUE_EXPR: "continue expression",
    YIELD_EXPR: "yield expression",
    BECOME_EXPR: "become expression",
    RECORD_EXPR: "struct expression",
    RECORD_EXPR_FIELD_LIST: "struct expression fields",
    RECORD_EXPR_FIELD: "struct expression field",
    UNDERSCORE_EXPR: "underscore expression",
    BOX_EXPR: "box expression",

    LET_STMT: "let statement",
    LET_ELSE: "let-else branch",
    EXPR_STMT: "expression statement",
}

/// Tokens whose text is part of the syntax fingerprint.
pub(crate) const TEXT_KINDS: TokenSet =
    LITERALS.union(TokenSet::new(&[IDENT, LIFETIME, SyntaxKind::UNKNOWN]));

/// Literal tokens.
pub const LITERALS: TokenSet = TokenSet::new(&[
    INT,
    FLOAT,
    CHAR,
    BYTE,
    STRING,
    RAW_STRING,
    BYTE_STRING,
    RAW_BYTE_STRING,
    C_STRING,
    RAW_C_STRING,
    TRUE_KW,
    FALSE_KW,
]);

/// String literals of every flavour.
pub const STRINGS: TokenSet =
    TokenSet::new(&[STRING, RAW_STRING, BYTE_STRING, RAW_BYTE_STRING, C_STRING, RAW_C_STRING]);

/// Item kinds, which may appear at the top level, in modules and in blocks.
pub const ITEMS: [SyntaxKind; 17] = [
    FN,
    STRUCT,
    UNION,
    ENUM,
    TRAIT,
    IMPL,
    TYPE_ALIAS,
    CONST,
    STATIC,
    MODULE,
    USE,
    EXTERN_CRATE,
    EXTERN_BLOCK,
    MACRO_RULES,
    MACRO_DEF,
    MACRO_CALL,
    SyntaxKind::ERROR,
];

pub(crate) fn keyword(word: &[u8]) -> Option<SyntaxKind> {
    // Keywords are two to eight bytes long; `Self` is the only one with an uppercase letter.
    if !(2..=8).contains(&word.len()) || !(word[0].is_ascii_lowercase() || word[0] == b'S') {
        return None;
    }
    Some(match word {
        b"as" => AS_KW,
        b"async" => ASYNC_KW,
        b"await" => AWAIT_KW,
        b"break" => BREAK_KW,
        b"const" => CONST_KW,
        b"continue" => CONTINUE_KW,
        b"crate" => CRATE_KW,
        b"dyn" => DYN_KW,
        b"else" => ELSE_KW,
        b"enum" => ENUM_KW,
        b"extern" => EXTERN_KW,
        b"false" => FALSE_KW,
        b"fn" => FN_KW,
        b"for" => FOR_KW,
        b"if" => IF_KW,
        b"impl" => IMPL_KW,
        b"in" => IN_KW,
        b"let" => LET_KW,
        b"loop" => LOOP_KW,
        b"match" => MATCH_KW,
        b"mod" => MOD_KW,
        b"move" => MOVE_KW,
        b"mut" => MUT_KW,
        b"pub" => PUB_KW,
        b"ref" => REF_KW,
        b"return" => RETURN_KW,
        b"self" => SELF_KW,
        b"Self" => SELF_TYPE_KW,
        b"static" => STATIC_KW,
        b"struct" => STRUCT_KW,
        b"super" => SUPER_KW,
        b"trait" => TRAIT_KW,
        b"true" => TRUE_KW,
        b"type" => TYPE_KW,
        b"unsafe" => UNSAFE_KW,
        b"use" => USE_KW,
        b"where" => WHERE_KW,
        b"while" => WHILE_KW,
        _ => return None,
    })
}
