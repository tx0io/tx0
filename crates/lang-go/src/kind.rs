//! Token, trivia and node kinds of Go.
//!
//! Node shapes, in the notation of the Go specification. Declared names are bare `IDENT`
//! tokens; names used in expressions are `NAME` nodes. A type that is also a valid
//! expression, such as `p.T` or `*T` in a conversion, is parsed as an expression wherever
//! an expression may appear; type nodes appear in type positions and for type literals.
//! Statement and declaration separators (`;`, written or inserted) are tokens of the list
//! that holds the statements, not of the statements themselves.
//!
//! ```text
//! SOURCE_FILE    = PACKAGE_CLAUSE ';' { (IMPORT_DECL | Decl) ';' } EOF
//! IMPORT_SPEC    = [IDENT | '.'] STRING
//! CONST_SPEC     = IDENT {',' IDENT} [Type] ['=' EXPR_LIST], and VAR_SPEC alike
//! TYPE_SPEC      = IDENT [TYPE_PARAMS] Type
//! ALIAS_SPEC     = IDENT [TYPE_PARAMS] '=' Type
//! FUNC_DECL      = 'func' [RECEIVER] IDENT [TYPE_PARAMS] PARAM_LIST [RESULT] [BLOCK]
//! TYPE_PARAM     = IDENT {',' IDENT} Constraint
//! PARAM_DECL     = [IDENT {',' IDENT}] ['...'] Type
//! RESULT         = '(' PARAM_DECL... ')' | Type
//! TYPE_NAME      = IDENT ['.' IDENT] [TYPE_ARGS]
//! FIELD_DECL     = IDENT {',' IDENT} Type [STRING] | ['*'] TYPE_NAME [STRING]
//! METHOD_ELEM    = IDENT PARAM_LIST [RESULT]
//! TYPE_ELEM      = Type | UNION_TYPE
//! COMPOSITE_LIT  = Type LITERAL_VALUE
//! KEYED_ELEMENT  = (Expr | LITERAL_VALUE) ':' (Expr | LITERAL_VALUE)
//! TYPE_ASSERT_EXPR = Expr '.' '(' (Type | 'type') ')'
//! ASSIGN_STMT    = EXPR_LIST AssignOp EXPR_LIST
//! IF_STMT        = 'if' [SimpleStmt ';'] Expr BLOCK ['else' (IF_STMT | BLOCK)]
//! TYPE_SWITCH_STMT = 'switch' [SimpleStmt ';'] (SHORT_VAR_DECL | EXPR_STMT) '{' CASE_CLAUSE... '}'
//! CASE_CLAUSE    = ('case' (EXPR_LIST | TYPE_LIST) | 'default') ':' {Stmt ';'}
//! FOR_STMT       = 'for' [Expr | FOR_CLAUSE | RANGE_CLAUSE] BLOCK
//! FOR_CLAUSE     = [SimpleStmt] ';' [Expr] ';' [SimpleStmt]
//! RANGE_CLAUSE   = [EXPR_LIST (':=' | '=')] 'range' Expr
//! ```

use tx0_syntax::{SyntaxKind, TokenSet};

tx0_syntax::kinds! {
    names: KIND_NAMES, descriptions: KIND_DESCRIPTIONS;

    WHITESPACE: "whitespace",
    LINE_COMMENT: "comment",
    BLOCK_COMMENT: "comment",

    IDENT: "identifier",
    INT: "integer literal",
    FLOAT: "floating-point literal",
    IMAG: "imaginary literal",
    RUNE: "rune literal",
    STRING: "string literal",

    BREAK_KW: "`break`",
    CASE_KW: "`case`",
    CHAN_KW: "`chan`",
    CONST_KW: "`const`",
    CONTINUE_KW: "`continue`",
    DEFAULT_KW: "`default`",
    DEFER_KW: "`defer`",
    ELSE_KW: "`else`",
    FALLTHROUGH_KW: "`fallthrough`",
    FOR_KW: "`for`",
    FUNC_KW: "`func`",
    GO_KW: "`go`",
    GOTO_KW: "`goto`",
    IF_KW: "`if`",
    IMPORT_KW: "`import`",
    INTERFACE_KW: "`interface`",
    MAP_KW: "`map`",
    PACKAGE_KW: "`package`",
    RANGE_KW: "`range`",
    RETURN_KW: "`return`",
    SELECT_KW: "`select`",
    STRUCT_KW: "`struct`",
    SWITCH_KW: "`switch`",
    TYPE_KW: "`type`",
    VAR_KW: "`var`",

    PLUS: "`+`",
    MINUS: "`-`",
    STAR: "`*`",
    SLASH: "`/`",
    PERCENT: "`%`",
    AMP: "`&`",
    PIPE: "`|`",
    CARET: "`^`",
    SHL: "`<<`",
    SHR: "`>>`",
    AMP_CARET: "`&^`",
    PLUS_EQ: "`+=`",
    MINUS_EQ: "`-=`",
    STAR_EQ: "`*=`",
    SLASH_EQ: "`/=`",
    PERCENT_EQ: "`%=`",
    AMP_EQ: "`&=`",
    PIPE_EQ: "`|=`",
    CARET_EQ: "`^=`",
    SHL_EQ: "`<<=`",
    SHR_EQ: "`>>=`",
    AMP_CARET_EQ: "`&^=`",
    AMP_AMP: "`&&`",
    PIPE_PIPE: "`||`",
    ARROW: "`<-`",
    PLUS_PLUS: "`++`",
    MINUS_MINUS: "`--`",
    EQ_EQ: "`==`",
    BANG_EQ: "`!=`",
    LT: "`<`",
    LT_EQ: "`<=`",
    GT: "`>`",
    GT_EQ: "`>=`",
    EQ: "`=`",
    COLON_EQ: "`:=`",
    BANG: "`!`",
    TILDE: "`~`",
    ELLIPSIS: "`...`",
    L_PAREN: "`(`",
    R_PAREN: "`)`",
    L_BRACK: "`[`",
    R_BRACK: "`]`",
    L_BRACE: "`{`",
    R_BRACE: "`}`",
    COMMA: "`,`",
    DOT: "`.`",
    SEMICOLON: "`;`",
    COLON: "`:`",

    SOURCE_FILE: "source file",
    PACKAGE_CLAUSE: "package clause",
    IMPORT_DECL: "import declaration",
    IMPORT_SPEC: "import",
    CONST_DECL: "constant declaration",
    CONST_SPEC: "constant",
    VAR_DECL: "variable declaration",
    VAR_SPEC: "variable",
    TYPE_DECL: "type declaration",
    TYPE_SPEC: "type definition",
    ALIAS_SPEC: "alias declaration",
    FUNC_DECL: "function declaration",
    RECEIVER: "receiver",
    TYPE_PARAMS: "type parameters",
    TYPE_PARAM: "type parameter",
    PARAM_LIST: "parameters",
    PARAM_DECL: "parameter",
    RESULT: "result",

    TYPE_NAME: "type name",
    TYPE_ARGS: "type arguments",
    POINTER_TYPE: "pointer type",
    ARRAY_TYPE: "array type",
    SLICE_TYPE: "slice type",
    MAP_TYPE: "map type",
    CHAN_TYPE: "channel type",
    FUNC_TYPE: "function type",
    STRUCT_TYPE: "struct type",
    FIELD_DECL: "field",
    INTERFACE_TYPE: "interface type",
    METHOD_ELEM: "method",
    TYPE_ELEM: "type element",
    UNION_TYPE: "union",
    TILDE_TYPE: "underlying type term",
    PAREN_TYPE: "parenthesized type",

    NAME: "name",
    LITERAL: "literal",
    COMPOSITE_LIT: "composite literal",
    LITERAL_VALUE: "literal value",
    KEYED_ELEMENT: "keyed element",
    FUNC_LIT: "function literal",
    PAREN_EXPR: "parenthesized expression",
    SELECTOR_EXPR: "selector",
    INDEX_EXPR: "index expression",
    SLICE_EXPR: "slice expression",
    TYPE_ASSERT_EXPR: "type assertion",
    CALL_EXPR: "call",
    ARG_LIST: "arguments",
    UNARY_EXPR: "unary expression",
    BINARY_EXPR: "binary expression",
    EXPR_LIST: "expression list",
    TYPE_LIST: "type list",

    BLOCK: "block",
    LABELED_STMT: "labeled statement",
    EXPR_STMT: "expression statement",
    SEND_STMT: "send statement",
    INC_DEC_STMT: "increment or decrement",
    ASSIGN_STMT: "assignment",
    SHORT_VAR_DECL: "short variable declaration",
    GO_STMT: "go statement",
    DEFER_STMT: "defer statement",
    RETURN_STMT: "return statement",
    BREAK_STMT: "break statement",
    CONTINUE_STMT: "continue statement",
    GOTO_STMT: "goto statement",
    FALLTHROUGH_STMT: "fallthrough statement",
    IF_STMT: "if statement",
    SWITCH_STMT: "switch statement",
    TYPE_SWITCH_STMT: "type switch",
    CASE_CLAUSE: "case clause",
    SELECT_STMT: "select statement",
    COMM_CLAUSE: "communication clause",
    FOR_STMT: "for statement",
    FOR_CLAUSE: "for clause",
    RANGE_CLAUSE: "range clause",
}

/// Tokens whose text is part of the syntax fingerprint.
pub(crate) const TEXT_KINDS: TokenSet =
    TokenSet::new(&[IDENT, INT, FLOAT, IMAG, RUNE, STRING, SyntaxKind::UNKNOWN]);

pub(crate) fn keyword(word: &[u8]) -> Option<SyntaxKind> {
    // Keywords are lowercase and two to eleven bytes long; most identifiers fail this.
    if !(2..=11).contains(&word.len()) || !word[0].is_ascii_lowercase() {
        return None;
    }
    Some(match word {
        b"break" => BREAK_KW,
        b"case" => CASE_KW,
        b"chan" => CHAN_KW,
        b"const" => CONST_KW,
        b"continue" => CONTINUE_KW,
        b"default" => DEFAULT_KW,
        b"defer" => DEFER_KW,
        b"else" => ELSE_KW,
        b"fallthrough" => FALLTHROUGH_KW,
        b"for" => FOR_KW,
        b"func" => FUNC_KW,
        b"go" => GO_KW,
        b"goto" => GOTO_KW,
        b"if" => IF_KW,
        b"import" => IMPORT_KW,
        b"interface" => INTERFACE_KW,
        b"map" => MAP_KW,
        b"package" => PACKAGE_KW,
        b"range" => RANGE_KW,
        b"return" => RETURN_KW,
        b"select" => SELECT_KW,
        b"struct" => STRUCT_KW,
        b"switch" => SWITCH_KW,
        b"type" => TYPE_KW,
        b"var" => VAR_KW,
        _ => return None,
    })
}
