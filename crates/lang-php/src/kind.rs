//! Token, trivia and node kinds of PHP.
//!
//! Some conventions hold throughout:
//!
//! - Text outside `<?php ... ?>` is an `INLINE_HTML` token, and the tags are tokens too. A
//!   closing tag ends a statement as `;` does, and takes the line break right after it,
//!   which PHP does not print.
//! - Keywords are matched without regard to case, as PHP does, and have kinds of their
//!   own, `true`, `false` and `null` included. After `->` and `?->` a keyword is an
//!   `IDENT`. Where PHP allows a keyword as a name, as for methods and class constants,
//!   its token keeps the keyword kind; [`NAME_LIKE`] lists every kind that can be one.
//! - `A\B`, `\A` and `namespace\A` are single `QUALIFIED_NAME` tokens.
//! - A string without interpolation is one `STRING` token, quotes included. A string with
//!   interpolation is an `INTERPOLATED_STRING` node of `"`, `STRING_FRAGMENT` tokens and
//!   the interpolated expressions. Heredocs, nowdocs and shell commands are nodes alike.
//! - Variables are `VARIABLE` nodes around one `VAR_NAME` token such as `$x`; `$$x` and
//!   `${expr}` are `VARIABLE_VARIABLE` nodes.
//! - Declared names are `NAME` nodes. Names used in expressions, as constants, called
//!   functions or classes, are `NAME_EXPR` nodes; member names after `->` and `::` are
//!   bare tokens. Names in types are `NAMED_TYPE` nodes.
//! - Modifiers before a declaration are grouped in a `MODIFIERS` node, and attributes in
//!   `ATTRIBUTE_LIST` nodes before it; both are left out when there are none.
//!
//! Node shapes, informally:
//!
//! ```text
//! SOURCE_FILE      = Stmt*
//! INLINE_HTML_STMT = INLINE_HTML OPEN_TAG? | OPEN_TAG
//! ECHO_STMT        = ('echo' | OPEN_TAG_ECHO) Expr (',' Expr)* End, where End is ';' or CLOSE_TAG
//! EMPTY_STMT       = ';' | CLOSE_TAG
//! EXPR_STMT        = Expr End
//! BLOCK            = '{' Stmt* '}'
//! COLON_BLOCK      = ':' Stmt*, the body in the alternative syntax
//! IF_STMT          = 'if' '(' Expr ')' Body ELSEIF_CLAUSE* ELSE_CLAUSE? ('endif' End)?, Body is Stmt | COLON_BLOCK
//! ELSEIF_CLAUSE    = 'elseif' '(' Expr ')' Body
//! ELSE_CLAUSE      = 'else' Body, where `else if` holds an IF_STMT
//! WHILE_STMT       = 'while' '(' Expr ')' Body ('endwhile' End)?
//! DO_STMT          = 'do' Stmt 'while' '(' Expr ')' End
//! FOR_STMT         = 'for' '(' FOR_INIT? ';' FOR_COND? ';' FOR_UPDATE? ')' Body ('endfor' End)?
//! FOR_INIT         = Expr (',' Expr)*, and FOR_COND and FOR_UPDATE alike
//! FOREACH_STMT     = 'foreach' '(' Expr 'as' (Expr '=>')? '&'? Expr ')' Body ('endforeach' End)?
//! SWITCH_STMT      = 'switch' '(' Expr ')' SWITCH_BODY
//! SWITCH_BODY      = ('{' | ':') (';' | CLOSE_TAG | OPEN_TAG)* CASE_CLAUSE* ('}' | 'endswitch' End)
//! CASE_CLAUSE      = ('case' Expr | 'default') (':' | ';') Stmt*
//! BREAK_STMT       = 'break' Expr? End, and CONTINUE_STMT alike
//! RETURN_STMT      = 'return' Expr? End
//! GLOBAL_STMT      = 'global' VARIABLE (',' VARIABLE)* End
//! STATIC_STMT      = 'static' STATIC_VAR (',' STATIC_VAR)* End
//! STATIC_VAR       = VARIABLE ('=' Expr)?
//! UNSET_STMT       = 'unset' '(' Expr (',' Expr)* ','? ')' End
//! TRY_STMT         = 'try' BLOCK CATCH_CLAUSE* FINALLY_CLAUSE?
//! CATCH_CLAUSE     = 'catch' '(' NAMED_TYPE ('|' NAMED_TYPE)* VARIABLE? ')' BLOCK
//! FINALLY_CLAUSE   = 'finally' BLOCK
//! GOTO_STMT        = 'goto' NAME End
//! LABEL_STMT       = NAME ':'
//! DECLARE_STMT     = 'declare' '(' DECLARE_ITEM (',' DECLARE_ITEM)* ')' (End | Stmt | COLON_BLOCK 'enddeclare' End)
//! DECLARE_ITEM     = IDENT '=' Expr
//! HALT_STMT        = '__halt_compiler' '(' ')' End INLINE_HTML?
//! NAMESPACE_DECL   = 'namespace' (IDENT | QUALIFIED_NAME)? (End | NAMESPACE_BODY)
//! NAMESPACE_BODY   = '{' Stmt* '}'
//! USE_DECL         = 'use' ('function' | 'const')? (USE_ITEM | USE_GROUP) (',' USE_ITEM)* End
//! USE_GROUP        = (IDENT | QUALIFIED_NAME) '\' '{' USE_ITEM (',' USE_ITEM)* ','? '}'
//! USE_ITEM         = ('function' | 'const')? (IDENT | QUALIFIED_NAME) ('as' NAME)?
//! CONST_DECL       = ATTRIBUTE_LIST* MODIFIERS? 'const' Type? CONST_ITEM (',' CONST_ITEM)* End
//! CONST_ITEM       = NAME '=' Expr
//! FUNCTION_DECL    = ATTRIBUTE_LIST* 'function' '&'? NAME PARAM_LIST RETURN_TYPE? BLOCK
//! CLASS_DECL       = ATTRIBUTE_LIST* MODIFIERS? 'class' NAME EXTENDS_CLAUSE? IMPLEMENTS_CLAUSE? CLASS_BODY
//! INTERFACE_DECL   = ATTRIBUTE_LIST* 'interface' NAME EXTENDS_CLAUSE? CLASS_BODY
//! TRAIT_DECL       = ATTRIBUTE_LIST* 'trait' NAME CLASS_BODY
//! ENUM_DECL        = ATTRIBUTE_LIST* 'enum' NAME (':' Type)? IMPLEMENTS_CLAUSE? CLASS_BODY, `enum` an IDENT
//! EXTENDS_CLAUSE   = 'extends' NAMED_TYPE (',' NAMED_TYPE)*, and IMPLEMENTS_CLAUSE alike
//! CLASS_BODY       = '{' Member* '}'
//! PROPERTY_DECL    = ATTRIBUTE_LIST* MODIFIERS Type? PROPERTY_ITEM (',' PROPERTY_ITEM)* ';'?, without ';' after hooks
//! PROPERTY_ITEM    = VARIABLE ('=' Expr)? PROPERTY_HOOKS?
//! PROPERTY_HOOKS   = '{' PROPERTY_HOOK* '}'
//! PROPERTY_HOOK    = ATTRIBUTE_LIST* MODIFIERS? '&'? IDENT PARAM_LIST? ('=>' Expr ';' | BLOCK | ';')
//! METHOD_DECL      = ATTRIBUTE_LIST* MODIFIERS? 'function' '&'? NAME PARAM_LIST RETURN_TYPE? (BLOCK | ';')
//! ENUM_CASE        = ATTRIBUTE_LIST* 'case' NAME ('=' Expr)? ';'
//! TRAIT_USE        = 'use' NAMED_TYPE (',' NAMED_TYPE)* (';' | '{' TRAIT_RULE* '}')
//! TRAIT_RULE       = the tokens of one `insteadof` or `as` rule up to its ';'
//! MODIFIERS        = ('public' | 'protected' | 'private' | 'static' | 'abstract' | 'final' | 'readonly' | 'var')+,
//!                    where the visibilities may be followed by '(' 'set' ')'
//! ATTRIBUTE_LIST   = '#[' ATTRIBUTE (',' ATTRIBUTE)* ','? ']'
//! ATTRIBUTE        = (IDENT | QUALIFIED_NAME) ARG_LIST?
//! PARAM_LIST       = '(' (PARAM (',' PARAM)* ','?)? ')'
//! PARAM            = ATTRIBUTE_LIST* MODIFIERS? Type? '&'? '...'? VARIABLE ('=' Expr)? PROPERTY_HOOKS?
//! RETURN_TYPE      = ':' Type
//! NAMED_TYPE       = IDENT | QUALIFIED_NAME | 'array' | 'callable' | 'static' | 'null' | 'false' | 'true'
//! NULLABLE_TYPE    = '?' Type
//! UNION_TYPE       = Type ('|' Type)+, and INTERSECTION_TYPE with '&'
//! PAREN_TYPE       = '(' Type ')'
//!
//! LITERAL          = INT | FLOAT | STRING | 'true' | 'false' | 'null'
//! INTERPOLATED_STRING = '"' Part* '"', where a part is a STRING_FRAGMENT or an interpolation
//! HEREDOC          = HEREDOC_START Part* HEREDOC_END
//! SHELL_EXEC       = '`' Part* '`'
//! INTERPOLATION    = (CURLY_OPEN | DOLLAR_BRACE) Expr '}'
//! VARIABLE         = VAR_NAME
//! VARIABLE_VARIABLE = '$' (VARIABLE | VARIABLE_VARIABLE | '{' Expr '}')
//! NAME_EXPR        = IDENT | QUALIFIED_NAME | 'static'
//! ARRAY_EXPR       = ('array' '(' | '[') (ARRAY_ELEMENT? ',')* ARRAY_ELEMENT? (')' | ']')
//! ARRAY_ELEMENT    = (Expr '=>')? '&'? Expr | '...' Expr
//! LIST_EXPR        = 'list' '(' (ARRAY_ELEMENT? ',')* ARRAY_ELEMENT? ')'
//! CALL_EXPR        = Expr ARG_LIST
//! ARG_LIST         = '(' (Arg (',' Arg)* ','?)? ')' | '(' '...' ')', where Arg is Expr | NAMED_ARG | SPREAD_ARG
//! NAMED_ARG        = NAME ':' Expr
//! SPREAD_ARG       = '...' Expr
//! PROPERTY_FETCH   = Expr ('->' | '?->') Member, where Member is IDENT | VARIABLE | MEMBER_EXPR
//! METHOD_CALL      = Expr ('->' | '?->') Member ARG_LIST
//! MEMBER_EXPR      = '{' Expr '}'
//! STATIC_PROPERTY  = Expr '::' (VARIABLE | VARIABLE_VARIABLE)
//! STATIC_CALL      = Expr '::' (NameLike | VARIABLE | MEMBER_EXPR) ARG_LIST
//! CLASS_CONST      = Expr '::' (NameLike | 'class')
//! INDEX_EXPR       = Expr '[' Expr? ']'
//! NEW_EXPR         = 'new' (NAME_EXPR | Expr | ANON_CLASS) ARG_LIST?
//! ANON_CLASS       = ATTRIBUTE_LIST* MODIFIERS? 'class' ARG_LIST? EXTENDS_CLAUSE? IMPLEMENTS_CLAUSE? CLASS_BODY
//! CLONE_EXPR       = 'clone' (Expr | ARG_LIST), and PRINT_EXPR, THROW_EXPR, INCLUDE_EXPR with Expr
//! YIELD_EXPR       = 'yield' (Expr ('=>' Expr)?)?
//! YIELD_FROM_EXPR  = 'yield' 'from' Expr, `from` an IDENT
//! ISSET_EXPR       = 'isset' '(' Expr (',' Expr)* ','? ')'
//! EMPTY_EXPR       = 'empty' '(' Expr ')', and EVAL_EXPR alike
//! EXIT_EXPR        = ('exit' | 'die') ('(' Expr? ')')?
//! CLOSURE          = ATTRIBUTE_LIST* 'static'? 'function' '&'? PARAM_LIST CLOSURE_USE? RETURN_TYPE? BLOCK
//! CLOSURE_USE      = 'use' '(' CLOSURE_VAR (',' CLOSURE_VAR)* ','? ')'
//! CLOSURE_VAR      = '&'? VARIABLE
//! ARROW_FN         = ATTRIBUTE_LIST* 'static'? 'fn' '&'? PARAM_LIST RETURN_TYPE? '=>' Expr
//! MATCH_EXPR       = 'match' '(' Expr ')' '{' (MATCH_ARM (',' MATCH_ARM)* ','?)? '}'
//! MATCH_ARM        = (Expr (',' Expr)* ','? | 'default') '=>' Expr
//! PAREN_EXPR       = '(' Expr ')'
//! CAST_EXPR        = CAST Expr
//! PREFIX_EXPR      = ('!' | '-' | '+' | '~' | '++' | '--' | '@') Expr
//! POSTFIX_EXPR     = Expr ('++' | '--')
//! BINARY_EXPR      = Expr Operator Expr
//! ASSIGN_EXPR      = Expr AssignOperator '&'? Expr
//! CONDITIONAL_EXPR = Expr '?' Expr? ':' Expr
//! INSTANCEOF_EXPR  = Expr 'instanceof' Expr
//! ```

use tx0_syntax::{SyntaxKind, TokenSet};

tx0_syntax::kinds! {
    names: KIND_NAMES, descriptions: KIND_DESCRIPTIONS;

    WHITESPACE: "whitespace",
    LINE_COMMENT: "comment",
    BLOCK_COMMENT: "comment",
    DOC_COMMENT: "documentation comment",

    INLINE_HTML: "inline HTML",
    OPEN_TAG: "`<?php`",
    OPEN_TAG_ECHO: "`<?=`",
    CLOSE_TAG: "`?>`",

    IDENT: "identifier",
    QUALIFIED_NAME: "qualified name",
    VAR_NAME: "variable",
    INT: "integer literal",
    FLOAT: "floating-point literal",
    STRING: "string literal",
    STRING_FRAGMENT: "string text",
    HEREDOC_START: "heredoc start",
    HEREDOC_END: "heredoc end",
    CAST: "cast",

    ABSTRACT_KW: "`abstract`",
    AND_KW: "`and`",
    ARRAY_KW: "`array`",
    AS_KW: "`as`",
    BREAK_KW: "`break`",
    CALLABLE_KW: "`callable`",
    CASE_KW: "`case`",
    CATCH_KW: "`catch`",
    CLASS_KW: "`class`",
    CLONE_KW: "`clone`",
    CONST_KW: "`const`",
    CONTINUE_KW: "`continue`",
    DECLARE_KW: "`declare`",
    DEFAULT_KW: "`default`",
    DIE_KW: "`die`",
    DO_KW: "`do`",
    ECHO_KW: "`echo`",
    ELSE_KW: "`else`",
    ELSEIF_KW: "`elseif`",
    EMPTY_KW: "`empty`",
    ENDDECLARE_KW: "`enddeclare`",
    ENDFOR_KW: "`endfor`",
    ENDFOREACH_KW: "`endforeach`",
    ENDIF_KW: "`endif`",
    ENDSWITCH_KW: "`endswitch`",
    ENDWHILE_KW: "`endwhile`",
    EVAL_KW: "`eval`",
    EXIT_KW: "`exit`",
    EXTENDS_KW: "`extends`",
    FALSE_KW: "`false`",
    FINAL_KW: "`final`",
    FINALLY_KW: "`finally`",
    FN_KW: "`fn`",
    FOR_KW: "`for`",
    FOREACH_KW: "`foreach`",
    FUNCTION_KW: "`function`",
    GLOBAL_KW: "`global`",
    GOTO_KW: "`goto`",
    HALT_COMPILER_KW: "`__halt_compiler`",
    IF_KW: "`if`",
    IMPLEMENTS_KW: "`implements`",
    INCLUDE_KW: "`include`",
    INCLUDE_ONCE_KW: "`include_once`",
    INSTANCEOF_KW: "`instanceof`",
    INSTEADOF_KW: "`insteadof`",
    INTERFACE_KW: "`interface`",
    ISSET_KW: "`isset`",
    LIST_KW: "`list`",
    MATCH_KW: "`match`",
    NAMESPACE_KW: "`namespace`",
    NEW_KW: "`new`",
    NULL_KW: "`null`",
    OR_KW: "`or`",
    PRINT_KW: "`print`",
    PRIVATE_KW: "`private`",
    PROTECTED_KW: "`protected`",
    PUBLIC_KW: "`public`",
    READONLY_KW: "`readonly`",
    REQUIRE_KW: "`require`",
    REQUIRE_ONCE_KW: "`require_once`",
    RETURN_KW: "`return`",
    STATIC_KW: "`static`",
    SWITCH_KW: "`switch`",
    THROW_KW: "`throw`",
    TRAIT_KW: "`trait`",
    TRUE_KW: "`true`",
    TRY_KW: "`try`",
    UNSET_KW: "`unset`",
    USE_KW: "`use`",
    VAR_KW: "`var`",
    WHILE_KW: "`while`",
    XOR_KW: "`xor`",
    YIELD_KW: "`yield`",

    SEMICOLON: "`;`",
    COMMA: "`,`",
    L_PAREN: "`(`",
    R_PAREN: "`)`",
    L_BRACK: "`[`",
    R_BRACK: "`]`",
    L_BRACE: "`{`",
    R_BRACE: "`}`",
    CURLY_OPEN: "`{`",
    DOLLAR_BRACE: "`${`",
    ATTR_OPEN: "`#[`",
    DQUOTE: "`\"`",
    BACKTICK: "`` ` ``",
    DOLLAR: "`$`",
    BACKSLASH: "`\\`",
    DOT: "`.`",
    DOT3: "`...`",
    ARROW: "`->`",
    NULLSAFE_ARROW: "`?->`",
    COLON2: "`::`",
    FAT_ARROW: "`=>`",
    QUESTION: "`?`",
    COLON: "`:`",
    AT: "`@`",
    EQ: "`=`",
    PLUS_EQ: "`+=`",
    MINUS_EQ: "`-=`",
    STAR_EQ: "`*=`",
    SLASH_EQ: "`/=`",
    DOT_EQ: "`.=`",
    PERCENT_EQ: "`%=`",
    STAR2_EQ: "`**=`",
    AMP_EQ: "`&=`",
    PIPE_EQ: "`|=`",
    CARET_EQ: "`^=`",
    LT2_EQ: "`<<=`",
    GT2_EQ: "`>>=`",
    QUESTION2_EQ: "`??=`",
    EQ2: "`==`",
    NEQ: "`!=`",
    EQ3: "`===`",
    NEQ2: "`!==`",
    LT: "`<`",
    GT: "`>`",
    LT_EQ: "`<=`",
    GT_EQ: "`>=`",
    SPACESHIP: "`<=>`",
    PLUS: "`+`",
    MINUS: "`-`",
    STAR: "`*`",
    SLASH: "`/`",
    PERCENT: "`%`",
    STAR2: "`**`",
    PLUS2: "`++`",
    MINUS2: "`--`",
    BANG: "`!`",
    TILDE: "`~`",
    AMP: "`&`",
    PIPE: "`|`",
    CARET: "`^`",
    LT2: "`<<`",
    GT2: "`>>`",
    AMP2: "`&&`",
    PIPE2: "`||`",
    QUESTION2: "`??`",
    PIPE_GT: "`|>`",

    SOURCE_FILE: "file",
    INLINE_HTML_STMT: "inline HTML",
    ECHO_STMT: "echo statement",
    EMPTY_STMT: "empty statement",
    EXPR_STMT: "expression statement",
    BLOCK: "block",
    COLON_BLOCK: "block",
    IF_STMT: "if statement",
    ELSEIF_CLAUSE: "elseif clause",
    ELSE_CLAUSE: "else clause",
    WHILE_STMT: "while statement",
    DO_STMT: "do statement",
    FOR_STMT: "for statement",
    FOR_INIT: "for initialization",
    FOR_COND: "for condition",
    FOR_UPDATE: "for update",
    FOREACH_STMT: "foreach statement",
    SWITCH_STMT: "switch statement",
    SWITCH_BODY: "switch body",
    CASE_CLAUSE: "case clause",
    BREAK_STMT: "break statement",
    CONTINUE_STMT: "continue statement",
    RETURN_STMT: "return statement",
    GLOBAL_STMT: "global statement",
    STATIC_STMT: "static statement",
    STATIC_VAR: "static variable",
    UNSET_STMT: "unset statement",
    TRY_STMT: "try statement",
    CATCH_CLAUSE: "catch clause",
    FINALLY_CLAUSE: "finally clause",
    GOTO_STMT: "goto statement",
    LABEL_STMT: "label",
    DECLARE_STMT: "declare statement",
    DECLARE_ITEM: "declare directive",
    HALT_STMT: "`__halt_compiler` statement",
    NAMESPACE_DECL: "namespace declaration",
    NAMESPACE_BODY: "namespace body",
    USE_DECL: "use declaration",
    USE_GROUP: "use group",
    USE_ITEM: "use item",
    CONST_DECL: "constant declaration",
    CONST_ITEM: "constant",
    FUNCTION_DECL: "function declaration",
    CLASS_DECL: "class declaration",
    INTERFACE_DECL: "interface declaration",
    TRAIT_DECL: "trait declaration",
    ENUM_DECL: "enum declaration",
    EXTENDS_CLAUSE: "extends clause",
    IMPLEMENTS_CLAUSE: "implements clause",
    CLASS_BODY: "class body",
    PROPERTY_DECL: "property declaration",
    PROPERTY_ITEM: "property",
    PROPERTY_HOOKS: "property hooks",
    PROPERTY_HOOK: "property hook",
    METHOD_DECL: "method declaration",
    ENUM_CASE: "enum case",
    TRAIT_USE: "trait use",
    TRAIT_RULE: "trait adaptation",
    MODIFIERS: "modifiers",
    ATTRIBUTE_LIST: "attributes",
    ATTRIBUTE: "attribute",
    PARAM_LIST: "parameter list",
    PARAM: "parameter",
    RETURN_TYPE: "return type",
    NAMED_TYPE: "type",
    NULLABLE_TYPE: "nullable type",
    UNION_TYPE: "union type",
    INTERSECTION_TYPE: "intersection type",
    PAREN_TYPE: "parenthesized type",
    NAME: "name",

    LITERAL: "literal",
    INTERPOLATED_STRING: "string",
    HEREDOC: "heredoc",
    SHELL_EXEC: "shell command",
    INTERPOLATION: "interpolation",
    VARIABLE: "variable",
    VARIABLE_VARIABLE: "variable variable",
    NAME_EXPR: "name",
    ARRAY_EXPR: "array",
    ARRAY_ELEMENT: "array element",
    LIST_EXPR: "list",
    CALL_EXPR: "call",
    ARG_LIST: "argument list",
    NAMED_ARG: "named argument",
    SPREAD_ARG: "spread argument",
    PROPERTY_FETCH: "property access",
    METHOD_CALL: "method call",
    MEMBER_EXPR: "member name expression",
    STATIC_PROPERTY: "static property access",
    STATIC_CALL: "static call",
    CLASS_CONST: "class constant access",
    INDEX_EXPR: "index expression",
    NEW_EXPR: "new expression",
    ANON_CLASS: "anonymous class",
    CLONE_EXPR: "clone expression",
    PRINT_EXPR: "print expression",
    THROW_EXPR: "throw expression",
    INCLUDE_EXPR: "include expression",
    YIELD_EXPR: "yield expression",
    YIELD_FROM_EXPR: "yield from expression",
    ISSET_EXPR: "isset expression",
    EMPTY_EXPR: "empty expression",
    EVAL_EXPR: "eval expression",
    EXIT_EXPR: "exit expression",
    CLOSURE: "closure",
    CLOSURE_USE: "closure use clause",
    CLOSURE_VAR: "captured variable",
    ARROW_FN: "arrow function",
    MATCH_EXPR: "match expression",
    MATCH_ARM: "match arm",
    PAREN_EXPR: "parenthesized expression",
    CAST_EXPR: "cast",
    PREFIX_EXPR: "prefix expression",
    POSTFIX_EXPR: "postfix expression",
    BINARY_EXPR: "binary expression",
    ASSIGN_EXPR: "assignment",
    CONDITIONAL_EXPR: "conditional expression",
    INSTANCEOF_EXPR: "instanceof expression",
}

/// Tokens whose text is part of the syntax fingerprint.
pub(crate) const TEXT_KINDS: TokenSet = TokenSet::new(&[
    INLINE_HTML,
    IDENT,
    QUALIFIED_NAME,
    VAR_NAME,
    INT,
    FLOAT,
    STRING,
    STRING_FRAGMENT,
    HEREDOC_START,
    HEREDOC_END,
    CAST,
    SyntaxKind::UNKNOWN,
]);

/// The keywords, all of which PHP accepts as names of methods, class constants and
/// properties and as labels of named arguments.
pub const KEYWORDS: TokenSet = TokenSet::new(&[
    ABSTRACT_KW,
    AND_KW,
    ARRAY_KW,
    AS_KW,
    BREAK_KW,
    CALLABLE_KW,
    CASE_KW,
    CATCH_KW,
    CLASS_KW,
    CLONE_KW,
    CONST_KW,
    CONTINUE_KW,
    DECLARE_KW,
    DEFAULT_KW,
    DIE_KW,
    DO_KW,
    ECHO_KW,
    ELSE_KW,
    ELSEIF_KW,
    EMPTY_KW,
    ENDDECLARE_KW,
    ENDFOR_KW,
    ENDFOREACH_KW,
    ENDIF_KW,
    ENDSWITCH_KW,
    ENDWHILE_KW,
    EVAL_KW,
    EXIT_KW,
    EXTENDS_KW,
    FALSE_KW,
    FINAL_KW,
    FINALLY_KW,
    FN_KW,
    FOR_KW,
    FOREACH_KW,
    FUNCTION_KW,
    GLOBAL_KW,
    GOTO_KW,
    HALT_COMPILER_KW,
    IF_KW,
    IMPLEMENTS_KW,
    INCLUDE_KW,
    INCLUDE_ONCE_KW,
    INSTANCEOF_KW,
    INSTEADOF_KW,
    INTERFACE_KW,
    ISSET_KW,
    LIST_KW,
    MATCH_KW,
    NAMESPACE_KW,
    NEW_KW,
    NULL_KW,
    OR_KW,
    PRINT_KW,
    PRIVATE_KW,
    PROTECTED_KW,
    PUBLIC_KW,
    READONLY_KW,
    REQUIRE_KW,
    REQUIRE_ONCE_KW,
    RETURN_KW,
    STATIC_KW,
    SWITCH_KW,
    THROW_KW,
    TRAIT_KW,
    TRUE_KW,
    TRY_KW,
    UNSET_KW,
    USE_KW,
    VAR_KW,
    WHILE_KW,
    XOR_KW,
    YIELD_KW,
]);

/// Every token kind that can be the name of a method, class constant or enum case.
pub const NAME_LIKE: TokenSet = KEYWORDS.union(TokenSet::new(&[IDENT]));

/// The assignment operators.
pub const ASSIGN_OPS: TokenSet = TokenSet::new(&[
    EQ,
    PLUS_EQ,
    MINUS_EQ,
    STAR_EQ,
    SLASH_EQ,
    DOT_EQ,
    PERCENT_EQ,
    STAR2_EQ,
    AMP_EQ,
    PIPE_EQ,
    CARET_EQ,
    LT2_EQ,
    GT2_EQ,
    QUESTION2_EQ,
]);

/// The kind of a keyword written as `word`, in any case, as PHP matches keywords.
#[must_use]
pub fn keyword(word: &[u8]) -> Option<SyntaxKind> {
    if word.len() < 2 || word.len() > 15 {
        return None;
    }
    let mut lower = [0u8; 15];
    for (slot, &byte) in lower.iter_mut().zip(word) {
        *slot = byte.to_ascii_lowercase();
    }
    Some(match &lower[..word.len()] {
        b"abstract" => ABSTRACT_KW,
        b"and" => AND_KW,
        b"array" => ARRAY_KW,
        b"as" => AS_KW,
        b"break" => BREAK_KW,
        b"callable" => CALLABLE_KW,
        b"case" => CASE_KW,
        b"catch" => CATCH_KW,
        b"class" => CLASS_KW,
        b"clone" => CLONE_KW,
        b"const" => CONST_KW,
        b"continue" => CONTINUE_KW,
        b"declare" => DECLARE_KW,
        b"default" => DEFAULT_KW,
        b"die" => DIE_KW,
        b"do" => DO_KW,
        b"echo" => ECHO_KW,
        b"else" => ELSE_KW,
        b"elseif" => ELSEIF_KW,
        b"empty" => EMPTY_KW,
        b"enddeclare" => ENDDECLARE_KW,
        b"endfor" => ENDFOR_KW,
        b"endforeach" => ENDFOREACH_KW,
        b"endif" => ENDIF_KW,
        b"endswitch" => ENDSWITCH_KW,
        b"endwhile" => ENDWHILE_KW,
        b"eval" => EVAL_KW,
        b"exit" => EXIT_KW,
        b"extends" => EXTENDS_KW,
        b"false" => FALSE_KW,
        b"final" => FINAL_KW,
        b"finally" => FINALLY_KW,
        b"fn" => FN_KW,
        b"for" => FOR_KW,
        b"foreach" => FOREACH_KW,
        b"function" => FUNCTION_KW,
        b"global" => GLOBAL_KW,
        b"goto" => GOTO_KW,
        b"__halt_compiler" => HALT_COMPILER_KW,
        b"if" => IF_KW,
        b"implements" => IMPLEMENTS_KW,
        b"include" => INCLUDE_KW,
        b"include_once" => INCLUDE_ONCE_KW,
        b"instanceof" => INSTANCEOF_KW,
        b"insteadof" => INSTEADOF_KW,
        b"interface" => INTERFACE_KW,
        b"isset" => ISSET_KW,
        b"list" => LIST_KW,
        b"match" => MATCH_KW,
        b"namespace" => NAMESPACE_KW,
        b"new" => NEW_KW,
        b"null" => NULL_KW,
        b"or" => OR_KW,
        b"print" => PRINT_KW,
        b"private" => PRIVATE_KW,
        b"protected" => PROTECTED_KW,
        b"public" => PUBLIC_KW,
        b"readonly" => READONLY_KW,
        b"require" => REQUIRE_KW,
        b"require_once" => REQUIRE_ONCE_KW,
        b"return" => RETURN_KW,
        b"static" => STATIC_KW,
        b"switch" => SWITCH_KW,
        b"throw" => THROW_KW,
        b"trait" => TRAIT_KW,
        b"true" => TRUE_KW,
        b"try" => TRY_KW,
        b"unset" => UNSET_KW,
        b"use" => USE_KW,
        b"var" => VAR_KW,
        b"while" => WHILE_KW,
        b"xor" => XOR_KW,
        b"yield" => YIELD_KW,
        _ => return None,
    })
}
