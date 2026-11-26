//! Token, trivia and node kinds of Python.
//!
//! `NEWLINE`, `INDENT` and `DEDENT` are empty tokens placed right after the last token of
//! a logical line, so line breaks, comments and indentation stay trivia of the token that
//! starts the next line. The `NEWLINE` and `;` that end simple statements belong to the
//! list holding the statements, not to the statements themselves. Soft keywords (`match`,
//! `case`, `type`, `_`) are `IDENT` tokens; the node around them says what they are.
//! Declared names are bare `IDENT` tokens; names used in expressions are `NAME` nodes.
//! Tuples without parentheses, as in `return a, b`, are `TUPLE_EXPR` nodes like those with.
//!
//! Node shapes, in the notation of the Python grammar:
//!
//! ```text
//! MODULE         = {Stmt | NEWLINE | ';'} EOF
//! BLOCK          = NEWLINE INDENT {Stmt | ';' | NEWLINE} DEDENT | SimpleStmt {';' SimpleStmt} [';'] NEWLINE
//! ASSIGN_STMT    = Expr '=' {Expr '='} (Expr | YIELD_EXPR)
//! ANN_ASSIGN_STMT = Expr ':' Expr ['=' (Expr | YIELD_EXPR)]
//! AUG_ASSIGN_STMT = Expr AugOp (Expr | YIELD_EXPR)
//! IMPORT_STMT    = 'import' IMPORT_ALIAS {',' IMPORT_ALIAS}
//! IMPORT_FROM_STMT = 'from' {'.' | '...'} [DOTTED_NAME] 'import' ('*' | ['('] IMPORT_ALIAS {',' IMPORT_ALIAS} [','] [')'])
//! IMPORT_ALIAS   = (DOTTED_NAME | IDENT) ['as' IDENT], a bare name after `from ... import`
//! TYPE_ALIAS_STMT = 'type' IDENT [TYPE_PARAMS] '=' Expr
//! IF_STMT        = 'if' Expr ':' BLOCK {ELIF_CLAUSE} [ELSE_CLAUSE]
//! FOR_STMT       = ['async'] 'for' Expr 'in' Expr ':' BLOCK [ELSE_CLAUSE]
//! TRY_STMT       = 'try' ':' BLOCK {EXCEPT_CLAUSE} [ELSE_CLAUSE] [FINALLY_CLAUSE]
//! EXCEPT_CLAUSE  = 'except' ['*'] [Expr ['as' IDENT]] ':' BLOCK
//! WITH_STMT      = ['async'] 'with' (['('] WITH_ITEM {',' WITH_ITEM} [','] [')']) ':' BLOCK
//! WITH_ITEM      = Expr ['as' Expr]
//! FUNCTION_DEF   = {DECORATOR} ['async'] 'def' IDENT [TYPE_PARAMS] PARAMETERS ['->' Expr] ':' BLOCK
//! CLASS_DEF      = {DECORATOR} 'class' IDENT [TYPE_PARAMS] [ARG_LIST] ':' BLOCK
//! DECORATOR      = '@' Expr NEWLINE
//! PARAMETERS     = '(' {(PARAM | STAR_PARAM | DOUBLE_STAR_PARAM | '*' | '/') ','} ')', without
//!                  parentheses and annotations after `lambda`
//! PARAM          = IDENT [':' Expr] ['=' Expr], and STAR_PARAM, DOUBLE_STAR_PARAM after '*', '**'
//! TYPE_PARAM     = ['*' | '**'] IDENT [':' Expr] ['=' Expr]
//! RAISE_STMT     = 'raise' [Expr ['from' Expr]]
//! MATCH_STMT     = 'match' Expr ':' MATCH_BLOCK
//! MATCH_BLOCK    = NEWLINE INDENT {CASE_CLAUSE} DEDENT
//! CASE_CLAUSE    = 'case' Pattern [GUARD] ':' BLOCK
//! GUARD          = 'if' Expr
//! AS_PATTERN     = Pattern 'as' IDENT
//! OR_PATTERN     = Pattern '|' Pattern {'|' Pattern}
//! SEQUENCE_PATTERN = ('[' | '(') {Pattern ','} (']' | ')'), or patterns with commas after `case`
//! MAPPING_PATTERN = '{' {MAPPING_ITEM ','} [DOUBLE_STAR_PATTERN [',']] '}'
//! MAPPING_ITEM   = (LITERAL_PATTERN | VALUE_PATTERN) ':' Pattern
//! CLASS_PATTERN  = DOTTED_NAME '(' {(Pattern | KEYWORD_PATTERN) ','} ')'
//! VALUE_PATTERN  = IDENT '.' IDENT {'.' IDENT}
//! LITERAL_PATTERN = ['-'] NUMBER [('+' | '-') NUMBER] | STRING_LIT | 'None' | 'True' | 'False'
//! STRING_LIT     = (STRING | FSTRING | TSTRING) {STRING | FSTRING | TSTRING}
//! FSTRING        = FSTRING_START {FSTRING_MIDDLE | REPLACEMENT_FIELD} FSTRING_END, and TSTRING alike
//! REPLACEMENT_FIELD = '{' Expr ['='] ['!' IDENT] [':' FORMAT_SPEC] '}'
//! FORMAT_SPEC    = {FSTRING_MIDDLE | TSTRING_MIDDLE | REPLACEMENT_FIELD}
//! ARG_LIST       = '(' {(Expr | KEYWORD_ARG | STARRED_EXPR | DOUBLE_STARRED_EXPR) ','} ')'
//!                | '(' GENERATOR_EXPR ')', where the generator shares the parentheses
//! LIST_COMP      = '[' Expr COMP_FOR {COMP_FOR | COMP_IF} ']', and SET_COMP, DICT_COMP alike
//! COMP_FOR       = ['async'] 'for' Expr 'in' Expr
//! SUBSCRIPT_EXPR = Expr '[' (Expr | SLICE | TUPLE_EXPR) ']'
//! SLICE          = [Expr] ':' [Expr] [':' [Expr]]
//! COMPARE_EXPR   = Expr CompOp Expr {CompOp Expr}, where `not in` and `is not` are two tokens
//! CONDITIONAL_EXPR = Expr 'if' Expr 'else' Expr
//! NAMED_EXPR     = NAME ':=' Expr
//! LAMBDA_EXPR    = 'lambda' [PARAMETERS] ':' Expr
//! YIELD_EXPR     = 'yield' ['from' Expr | Expr]
//! ```

use tx0_syntax::{SyntaxKind, TokenSet};

tx0_syntax::kinds! {
    names: KIND_NAMES, descriptions: KIND_DESCRIPTIONS;

    WHITESPACE: "whitespace",
    COMMENT: "comment",
    CONTINUATION: "line continuation",

    IDENT: "name",
    INT: "integer literal",
    FLOAT: "floating-point literal",
    IMAG: "imaginary literal",
    STRING: "string literal",
    FSTRING_START: "f-string",
    FSTRING_MIDDLE: "f-string text",
    FSTRING_END: "end of f-string",
    TSTRING_START: "t-string",
    TSTRING_MIDDLE: "t-string text",
    TSTRING_END: "end of t-string",
    NEWLINE: "newline",
    INDENT: "indent",
    DEDENT: "dedent",

    FALSE_KW: "`False`",
    NONE_KW: "`None`",
    TRUE_KW: "`True`",
    AND_KW: "`and`",
    AS_KW: "`as`",
    ASSERT_KW: "`assert`",
    ASYNC_KW: "`async`",
    AWAIT_KW: "`await`",
    BREAK_KW: "`break`",
    CLASS_KW: "`class`",
    CONTINUE_KW: "`continue`",
    DEF_KW: "`def`",
    DEL_KW: "`del`",
    ELIF_KW: "`elif`",
    ELSE_KW: "`else`",
    EXCEPT_KW: "`except`",
    FINALLY_KW: "`finally`",
    FOR_KW: "`for`",
    FROM_KW: "`from`",
    GLOBAL_KW: "`global`",
    IF_KW: "`if`",
    IMPORT_KW: "`import`",
    IN_KW: "`in`",
    IS_KW: "`is`",
    LAMBDA_KW: "`lambda`",
    NONLOCAL_KW: "`nonlocal`",
    NOT_KW: "`not`",
    OR_KW: "`or`",
    PASS_KW: "`pass`",
    RAISE_KW: "`raise`",
    RETURN_KW: "`return`",
    TRY_KW: "`try`",
    WHILE_KW: "`while`",
    WITH_KW: "`with`",
    YIELD_KW: "`yield`",

    PLUS: "`+`",
    MINUS: "`-`",
    STAR: "`*`",
    STAR_STAR: "`**`",
    SLASH: "`/`",
    SLASH_SLASH: "`//`",
    PERCENT: "`%`",
    AT: "`@`",
    SHL: "`<<`",
    SHR: "`>>`",
    AMP: "`&`",
    PIPE: "`|`",
    CARET: "`^`",
    TILDE: "`~`",
    COLON_EQ: "`:=`",
    LT: "`<`",
    GT: "`>`",
    LT_EQ: "`<=`",
    GT_EQ: "`>=`",
    EQ_EQ: "`==`",
    BANG_EQ: "`!=`",
    BANG: "`!`",
    L_PAREN: "`(`",
    R_PAREN: "`)`",
    L_BRACK: "`[`",
    R_BRACK: "`]`",
    L_BRACE: "`{`",
    R_BRACE: "`}`",
    COMMA: "`,`",
    COLON: "`:`",
    DOT: "`.`",
    ELLIPSIS: "`...`",
    SEMICOLON: "`;`",
    EQ: "`=`",
    ARROW: "`->`",
    PLUS_EQ: "`+=`",
    MINUS_EQ: "`-=`",
    STAR_EQ: "`*=`",
    STAR_STAR_EQ: "`**=`",
    SLASH_EQ: "`/=`",
    SLASH_SLASH_EQ: "`//=`",
    PERCENT_EQ: "`%=`",
    AT_EQ: "`@=`",
    AMP_EQ: "`&=`",
    PIPE_EQ: "`|=`",
    CARET_EQ: "`^=`",
    SHL_EQ: "`<<=`",
    SHR_EQ: "`>>=`",

    MODULE: "module",
    BLOCK: "block",

    EXPR_STMT: "expression statement",
    ASSIGN_STMT: "assignment",
    ANN_ASSIGN_STMT: "annotated assignment",
    AUG_ASSIGN_STMT: "augmented assignment",
    PASS_STMT: "pass statement",
    BREAK_STMT: "break statement",
    CONTINUE_STMT: "continue statement",
    RETURN_STMT: "return statement",
    RAISE_STMT: "raise statement",
    DEL_STMT: "del statement",
    GLOBAL_STMT: "global statement",
    NONLOCAL_STMT: "nonlocal statement",
    ASSERT_STMT: "assert statement",
    IMPORT_STMT: "import statement",
    IMPORT_FROM_STMT: "from import",
    IMPORT_ALIAS: "imported name",
    DOTTED_NAME: "dotted name",
    TYPE_ALIAS_STMT: "type alias",

    IF_STMT: "if statement",
    ELIF_CLAUSE: "elif clause",
    ELSE_CLAUSE: "else clause",
    WHILE_STMT: "while statement",
    FOR_STMT: "for statement",
    TRY_STMT: "try statement",
    EXCEPT_CLAUSE: "except clause",
    FINALLY_CLAUSE: "finally clause",
    WITH_STMT: "with statement",
    WITH_ITEM: "context manager",
    FUNCTION_DEF: "function definition",
    CLASS_DEF: "class definition",
    DECORATOR: "decorator",
    PARAMETERS: "parameters",
    PARAM: "parameter",
    STAR_PARAM: "variadic parameter",
    DOUBLE_STAR_PARAM: "keyword parameter",
    TYPE_PARAMS: "type parameters",
    TYPE_PARAM: "type parameter",

    MATCH_STMT: "match statement",
    MATCH_BLOCK: "match block",
    CASE_CLAUSE: "case clause",
    GUARD: "guard",
    AS_PATTERN: "as pattern",
    OR_PATTERN: "or pattern",
    CAPTURE_PATTERN: "capture pattern",
    WILDCARD_PATTERN: "wildcard pattern",
    VALUE_PATTERN: "value pattern",
    LITERAL_PATTERN: "literal pattern",
    GROUP_PATTERN: "group pattern",
    SEQUENCE_PATTERN: "sequence pattern",
    STAR_PATTERN: "star pattern",
    MAPPING_PATTERN: "mapping pattern",
    MAPPING_ITEM: "mapping item",
    DOUBLE_STAR_PATTERN: "double star pattern",
    CLASS_PATTERN: "class pattern",
    KEYWORD_PATTERN: "keyword pattern",

    NAME: "name",
    LITERAL: "literal",
    STRING_LIT: "string",
    FSTRING: "f-string",
    TSTRING: "t-string",
    REPLACEMENT_FIELD: "replacement field",
    FORMAT_SPEC: "format specification",
    PAREN_EXPR: "parenthesized expression",
    TUPLE_EXPR: "tuple",
    LIST_EXPR: "list",
    LIST_COMP: "list comprehension",
    SET_EXPR: "set",
    SET_COMP: "set comprehension",
    DICT_EXPR: "dict",
    DICT_COMP: "dict comprehension",
    DICT_ENTRY: "dict entry",
    GENERATOR_EXPR: "generator expression",
    COMP_FOR: "comprehension for clause",
    COMP_IF: "comprehension if clause",
    ATTRIBUTE_EXPR: "attribute",
    SUBSCRIPT_EXPR: "subscript",
    SLICE: "slice",
    CALL_EXPR: "function call",
    ARG_LIST: "arguments",
    KEYWORD_ARG: "keyword argument",
    STARRED_EXPR: "starred expression",
    DOUBLE_STARRED_EXPR: "double starred expression",
    AWAIT_EXPR: "await expression",
    UNARY_EXPR: "unary expression",
    BINARY_EXPR: "binary expression",
    COMPARE_EXPR: "comparison",
    CONDITIONAL_EXPR: "conditional expression",
    LAMBDA_EXPR: "lambda",
    NAMED_EXPR: "named expression",
    YIELD_EXPR: "yield expression",
}

/// Tokens whose text is part of the syntax fingerprint.
pub(crate) const TEXT_KINDS: TokenSet = TokenSet::new(&[
    IDENT,
    INT,
    FLOAT,
    IMAG,
    STRING,
    FSTRING_START,
    FSTRING_MIDDLE,
    FSTRING_END,
    TSTRING_START,
    TSTRING_MIDDLE,
    TSTRING_END,
    SyntaxKind::UNKNOWN,
]);

pub(crate) fn keyword(word: &[u8]) -> Option<SyntaxKind> {
    // Keywords are two to eight bytes long and start with a letter that is lowercase,
    // except for the three constants.
    if !(2..=8).contains(&word.len()) || !(word[0].is_ascii_lowercase() || b"FNT".contains(&word[0])) {
        return None;
    }
    Some(match word {
        b"False" => FALSE_KW,
        b"None" => NONE_KW,
        b"True" => TRUE_KW,
        b"and" => AND_KW,
        b"as" => AS_KW,
        b"assert" => ASSERT_KW,
        b"async" => ASYNC_KW,
        b"await" => AWAIT_KW,
        b"break" => BREAK_KW,
        b"class" => CLASS_KW,
        b"continue" => CONTINUE_KW,
        b"def" => DEF_KW,
        b"del" => DEL_KW,
        b"elif" => ELIF_KW,
        b"else" => ELSE_KW,
        b"except" => EXCEPT_KW,
        b"finally" => FINALLY_KW,
        b"for" => FOR_KW,
        b"from" => FROM_KW,
        b"global" => GLOBAL_KW,
        b"if" => IF_KW,
        b"import" => IMPORT_KW,
        b"in" => IN_KW,
        b"is" => IS_KW,
        b"lambda" => LAMBDA_KW,
        b"nonlocal" => NONLOCAL_KW,
        b"not" => NOT_KW,
        b"or" => OR_KW,
        b"pass" => PASS_KW,
        b"raise" => RAISE_KW,
        b"return" => RETURN_KW,
        b"try" => TRY_KW,
        b"while" => WHILE_KW,
        b"with" => WITH_KW,
        b"yield" => YIELD_KW,
        _ => return None,
    })
}
