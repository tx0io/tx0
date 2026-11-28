//! Token, trivia and node kinds of SQL, shared by all dialects.
//!
//! - Words that are keywords in some dialect have kinds of their own, in every dialect.
//!   Most of them may also be names: where a keyword is used as a name, its token keeps the
//!   keyword kind, and the parser decides by position. Other words, also ones that are
//!   keywords somewhere, such as `RETURNING` or `NOCOUNT`, are `IDENT` tokens that the
//!   parser recognizes by their text, ignoring case.
//! - Quoted names (`"a"`, `` `a` ``, `[a]`) are `QUOTED_IDENT`. Parameters and variables
//!   (`@a`, `@@a`, `:a`, `$1`, `?`, `&a`) are `VARIABLE`.
//! - A PostgreSQL routine body in dollar quotes, `AS $$ ... $$`, is lexed as code when it
//!   starts like code: the quotes are `DOLLAR_QUOTE` tokens around the tokens of the body.
//!   Other dollar-quoted text is a `STRING`.
//! - Batch separators are tokens of the file: `GO` on a line of its own (T-SQL), `/` on a
//!   line of its own (Oracle), a `DELIMITER` command and the statement ends it declares
//!   (MySQL client scripts). Lines of Oracle client commands, such as `PROMPT` or `SET
//!   SERVEROUTPUT ON`, are trivia.
//!
//! Node shapes. Names in DML and DDL are `OBJECT_NAME` nodes, names in expressions
//! `NAME_REF` nodes; both hold name tokens separated by `.`. Statement separators are
//! tokens of the list that holds the statements.
//!
//! ```text
//! SOURCE_FILE     = { Stmt | ';' | GO_SEP | SLASH_SEP | DELIMITER_CMD | DELIMITER_END }
//! SELECT_STMT     = [WITH_CLAUSE] Query [ORDER_BY_CLAUSE] [LIMIT_CLAUSE] {locking}
//! Query           = QUERY_SPEC | COMPOUND_QUERY | VALUES_CLAUSE | SUBQUERY
//! QUERY_SPEC      = 'select' [TOP_CLAUSE] ['distinct' | 'all'] SELECT_LIST [INTO_CLAUSE]
//!                   [FROM_CLAUSE] [WHERE_CLAUSE] [GROUP_BY_CLAUSE] [HAVING_CLAUSE]
//! COMPOUND_QUERY  = Query ('union' | 'intersect' | 'except' | 'minus') ['all' | 'distinct'] Query
//! SELECT_ITEM     = (Expr | STAR_EXPR) [ALIAS] | ALIAS '=' Expr
//! FROM_CLAUSE     = 'from' TableRef {',' TableRef}
//! TableRef        = TABLE_REF | DERIVED_TABLE | JOIN_EXPR | CALL_EXPR [ALIAS]
//! TABLE_REF       = OBJECT_NAME [ALIAS] [TABLE_HINT]
//! JOIN_EXPR       = TableRef {join words} 'join' TableRef [JOIN_CONDITION | USING_CLAUSE]
//! INSERT_STMT     = [WITH_CLAUSE] 'insert' ['into'] OBJECT_NAME [COLUMN_LIST] [OUTPUT_CLAUSE]
//!                   (SELECT_STMT | 'default' 'values') [ON_CONFLICT_CLAUSE] [RETURNING_CLAUSE]
//! UPDATE_STMT     = [WITH_CLAUSE] 'update' [TOP_CLAUSE] TableRef SET_CLAUSE [OUTPUT_CLAUSE]
//!                   [FROM_CLAUSE] [WHERE_CLAUSE] [RETURNING_CLAUSE]
//! DELETE_STMT     = [WITH_CLAUSE] 'delete' [TOP_CLAUSE] ['from'] TableRef [OUTPUT_CLAUSE]
//!                   [FROM_CLAUSE | USING_CLAUSE] [WHERE_CLAUSE] [RETURNING_CLAUSE]
//! CREATE_TABLE_STMT = 'create' {word} 'table' [if not exists] OBJECT_NAME
//!                   (TABLE_ELEMENTS | 'as' SELECT_STMT) {option}
//! TABLE_ELEMENTS  = '(' (COLUMN_DEF | TABLE_CONSTRAINT) {',' ...} ')'
//! COLUMN_DEF      = name DATA_TYPE {COLUMN_CONSTRAINT}
//! CREATE_FUNCTION_STMT, CREATE_PROCEDURE_STMT, CREATE_TRIGGER_STMT
//!                 = 'create' ... name [PARAM_LIST] [RETURNS_CLAUSE] {option} Body
//! Body            = BLOCK | STRING | Stmt {Stmt}   (by dialect)
//! BLOCK           = [label] ['declare' DECLARE_SECTION] 'begin' {Stmt} [EXCEPTION_SECTION] 'end' [name]
//! IF_STMT         = 'if' Expr 'then' STMT_LIST {ELSIF_CLAUSE} [ELSE_CLAUSE] 'end' 'if'
//!                 | 'if' Expr Stmt [ELSE_CLAUSE]                       (T-SQL)
//! Expr            = BINARY_EXPR | PREFIX_EXPR | PAREN_EXPR | ROW_EXPR | LITERAL | NAME_REF
//!                 | VARIABLE_REF | CALL_EXPR | CASE_EXPR | CAST_EXPR | IS_EXPR | IN_EXPR
//!                 | BETWEEN_EXPR | LIKE_EXPR | EXISTS_EXPR | SUBQUERY | QUANTIFIED_EXPR
//!                 | POSTFIX_CAST | INDEX_EXPR | COLLATE_EXPR | ATTRIBUTE_EXPR | ARRAY_EXPR
//! GENERIC_STMT    = word {balanced tokens}      (statements the grammar does not model)
//! ```

use tx0_syntax::{SyntaxKind, TokenSet};

tx0_syntax::kinds! {
    names: KIND_NAMES, descriptions: KIND_DESCRIPTIONS;

    WHITESPACE: "whitespace",
    LINE_COMMENT: "comment",
    BLOCK_COMMENT: "comment",
    SCRIPT_COMMAND: "client command",

    IDENT: "identifier",
    QUOTED_IDENT: "quoted identifier",
    VARIABLE: "variable or parameter",
    INT: "integer literal",
    FLOAT: "numeric literal",
    STRING: "string literal",

    GO_SEP: "`GO`",
    SLASH_SEP: "`/` on its own line",
    DELIMITER_CMD: "`DELIMITER` command",
    DELIMITER_END: "statement delimiter",

    L_PAREN: "`(`",
    R_PAREN: "`)`",
    L_BRACK: "`[`",
    R_BRACK: "`]`",
    L_BRACE: "`{`",
    R_BRACE: "`}`",
    COMMA: "`,`",
    SEMICOLON: "`;`",
    DOT: "`.`",
    DOT2: "`..`",
    COLON: "`:`",
    COLON2: "`::`",
    COLON_EQ: "`:=`",
    FAT_ARROW: "`=>`",
    PLUS: "`+`",
    MINUS: "`-`",
    STAR: "`*`",
    SLASH: "`/`",
    PERCENT: "`%`",
    CARET: "`^`",
    PIPE: "`|`",
    PIPE2: "`||`",
    AMP: "`&`",
    TILDE: "`~`",
    BANG: "`!`",
    EQ: "`=`",
    EQ2: "`==`",
    NEQ: "`<>` or `!=`",
    LT: "`<`",
    GT: "`>`",
    LT_EQ: "`<=`",
    GT_EQ: "`>=`",
    SHL: "`<<`",
    SHR: "`>>`",
    ARROW: "`->`",
    ARROW2: "`->>`",
    OPERATOR: "operator",
    DOLLAR_QUOTE: "dollar quote",

    ADD_KW: "`ADD`",
    ALL_KW: "`ALL`",
    ALTER_KW: "`ALTER`",
    AND_KW: "`AND`",
    ANY_KW: "`ANY`",
    AS_KW: "`AS`",
    ASC_KW: "`ASC`",
    BEGIN_KW: "`BEGIN`",
    BETWEEN_KW: "`BETWEEN`",
    BODY_KW: "`BODY`",
    BREAK_KW: "`BREAK`",
    BY_KW: "`BY`",
    CALL_KW: "`CALL`",
    CASE_KW: "`CASE`",
    CAST_KW: "`CAST`",
    CATCH_KW: "`CATCH`",
    CHECK_KW: "`CHECK`",
    CLOSE_KW: "`CLOSE`",
    COLLATE_KW: "`COLLATE`",
    COLUMN_KW: "`COLUMN`",
    COMMIT_KW: "`COMMIT`",
    CONSTRAINT_KW: "`CONSTRAINT`",
    CONTINUE_KW: "`CONTINUE`",
    CREATE_KW: "`CREATE`",
    CROSS_KW: "`CROSS`",
    CURSOR_KW: "`CURSOR`",
    DATABASE_KW: "`DATABASE`",
    DEALLOCATE_KW: "`DEALLOCATE`",
    DECLARE_KW: "`DECLARE`",
    DEFAULT_KW: "`DEFAULT`",
    DELETE_KW: "`DELETE`",
    DESC_KW: "`DESC`",
    DISTINCT_KW: "`DISTINCT`",
    DO_KW: "`DO`",
    DROP_KW: "`DROP`",
    ELSE_KW: "`ELSE`",
    ELSEIF_KW: "`ELSEIF`",
    ELSIF_KW: "`ELSIF`",
    END_KW: "`END`",
    ESCAPE_KW: "`ESCAPE`",
    EXCEPT_KW: "`EXCEPT`",
    EXCEPTION_KW: "`EXCEPTION`",
    EXEC_KW: "`EXEC`",
    EXECUTE_KW: "`EXECUTE`",
    EXISTS_KW: "`EXISTS`",
    EXIT_KW: "`EXIT`",
    FALSE_KW: "`FALSE`",
    FETCH_KW: "`FETCH`",
    FOR_KW: "`FOR`",
    FOREIGN_KW: "`FOREIGN`",
    FROM_KW: "`FROM`",
    FULL_KW: "`FULL`",
    FUNCTION_KW: "`FUNCTION`",
    GOTO_KW: "`GOTO`",
    GRANT_KW: "`GRANT`",
    GROUP_KW: "`GROUP`",
    HANDLER_KW: "`HANDLER`",
    HAVING_KW: "`HAVING`",
    IF_KW: "`IF`",
    IMMEDIATE_KW: "`IMMEDIATE`",
    IN_KW: "`IN`",
    INDEX_KW: "`INDEX`",
    INNER_KW: "`INNER`",
    INSERT_KW: "`INSERT`",
    INTERSECT_KW: "`INTERSECT`",
    INTERVAL_KW: "`INTERVAL`",
    INTO_KW: "`INTO`",
    IS_KW: "`IS`",
    JOIN_KW: "`JOIN`",
    KEY_KW: "`KEY`",
    LANGUAGE_KW: "`LANGUAGE`",
    LEFT_KW: "`LEFT`",
    LIKE_KW: "`LIKE`",
    LIMIT_KW: "`LIMIT`",
    LOOP_KW: "`LOOP`",
    MERGE_KW: "`MERGE`",
    MINUS_KW: "`MINUS`",
    NATURAL_KW: "`NATURAL`",
    NOT_KW: "`NOT`",
    NULL_KW: "`NULL`",
    NULLS_KW: "`NULLS`",
    OFFSET_KW: "`OFFSET`",
    ON_KW: "`ON`",
    OPEN_KW: "`OPEN`",
    OR_KW: "`OR`",
    ORDER_KW: "`ORDER`",
    OUTER_KW: "`OUTER`",
    OVER_KW: "`OVER`",
    PACKAGE_KW: "`PACKAGE`",
    PARTITION_KW: "`PARTITION`",
    PRAGMA_KW: "`PRAGMA`",
    PRIMARY_KW: "`PRIMARY`",
    PRINT_KW: "`PRINT`",
    PROC_KW: "`PROC`",
    PROCEDURE_KW: "`PROCEDURE`",
    PUBLIC_KW: "`PUBLIC`",
    RAISE_KW: "`RAISE`",
    RECURSIVE_KW: "`RECURSIVE`",
    REFERENCES_KW: "`REFERENCES`",
    REPEAT_KW: "`REPEAT`",
    REPLACE_KW: "`REPLACE`",
    RETURN_KW: "`RETURN`",
    RETURNS_KW: "`RETURNS`",
    REVOKE_KW: "`REVOKE`",
    RIGHT_KW: "`RIGHT`",
    ROLLBACK_KW: "`ROLLBACK`",
    SAVEPOINT_KW: "`SAVEPOINT`",
    SCHEMA_KW: "`SCHEMA`",
    SELECT_KW: "`SELECT`",
    SEQUENCE_KW: "`SEQUENCE`",
    SET_KW: "`SET`",
    SOME_KW: "`SOME`",
    TABLE_KW: "`TABLE`",
    THEN_KW: "`THEN`",
    THROW_KW: "`THROW`",
    TO_KW: "`TO`",
    TOP_KW: "`TOP`",
    TRAN_KW: "`TRAN`",
    TRANSACTION_KW: "`TRANSACTION`",
    TRIGGER_KW: "`TRIGGER`",
    TRUE_KW: "`TRUE`",
    TRUNCATE_KW: "`TRUNCATE`",
    TRY_KW: "`TRY`",
    TYPE_KW: "`TYPE`",
    UNION_KW: "`UNION`",
    UNIQUE_KW: "`UNIQUE`",
    UNTIL_KW: "`UNTIL`",
    UPDATE_KW: "`UPDATE`",
    USE_KW: "`USE`",
    USING_KW: "`USING`",
    VALUES_KW: "`VALUES`",
    VIEW_KW: "`VIEW`",
    WHEN_KW: "`WHEN`",
    WHERE_KW: "`WHERE`",
    WHILE_KW: "`WHILE`",
    WINDOW_KW: "`WINDOW`",
    WITH_KW: "`WITH`",

    SOURCE_FILE: "file",

    SELECT_STMT: "query",
    QUERY_SPEC: "`SELECT` clause",
    COMPOUND_QUERY: "set operation",
    VALUES_CLAUSE: "`VALUES` list",
    WITH_CLAUSE: "`WITH` clause",
    CTE: "common table expression",
    SELECT_LIST: "select list",
    SELECT_ITEM: "select item",
    ALIAS: "alias",
    TOP_CLAUSE: "`TOP` clause",
    INTO_CLAUSE: "`INTO` clause",
    FROM_CLAUSE: "`FROM` clause",
    TABLE_REF: "table",
    DERIVED_TABLE: "derived table",
    JOIN_EXPR: "join",
    JOIN_CONDITION: "join condition",
    USING_CLAUSE: "`USING` clause",
    TABLE_HINT: "table hint",
    WHERE_CLAUSE: "`WHERE` clause",
    GROUP_BY_CLAUSE: "`GROUP BY` clause",
    HAVING_CLAUSE: "`HAVING` clause",
    WINDOW_CLAUSE: "`WINDOW` clause",
    ORDER_BY_CLAUSE: "`ORDER BY` clause",
    ORDER_ITEM: "sort key",
    LIMIT_CLAUSE: "row limit",
    LOCKING_CLAUSE: "locking clause",
    QUERY_OPTION: "query option",

    INSERT_STMT: "`INSERT` statement",
    UPDATE_STMT: "`UPDATE` statement",
    DELETE_STMT: "`DELETE` statement",
    MERGE_STMT: "`MERGE` statement",
    TRUNCATE_STMT: "`TRUNCATE` statement",
    COLUMN_LIST: "column list",
    SET_CLAUSE: "`SET` clause",
    ASSIGNMENT: "assignment",
    RETURNING_CLAUSE: "`RETURNING` clause",
    OUTPUT_CLAUSE: "`OUTPUT` clause",
    ON_CONFLICT_CLAUSE: "conflict clause",
    MERGE_WHEN: "`WHEN` branch of `MERGE`",

    CREATE_TABLE_STMT: "`CREATE TABLE` statement",
    CREATE_VIEW_STMT: "`CREATE VIEW` statement",
    CREATE_INDEX_STMT: "`CREATE INDEX` statement",
    CREATE_FUNCTION_STMT: "`CREATE FUNCTION` statement",
    CREATE_PROCEDURE_STMT: "`CREATE PROCEDURE` statement",
    CREATE_TRIGGER_STMT: "`CREATE TRIGGER` statement",
    CREATE_PACKAGE_STMT: "`CREATE PACKAGE` statement",
    CREATE_PACKAGE_BODY_STMT: "`CREATE PACKAGE BODY` statement",
    ALTER_TABLE_STMT: "`ALTER TABLE` statement",
    DROP_STMT: "`DROP` statement",
    GRANT_STMT: "`GRANT` statement",
    REVOKE_STMT: "`REVOKE` statement",
    OBJECT_NAME: "object name",
    TABLE_ELEMENTS: "table elements",
    COLUMN_DEF: "column definition",
    COLUMN_CONSTRAINT: "column constraint",
    TABLE_CONSTRAINT: "table constraint",
    DATA_TYPE: "data type",
    ALTER_ACTION: "alteration",
    TABLE_OPTION: "table option",
    INDEX_COLUMNS: "index columns",

    PARAM_LIST: "parameter list",
    PARAM: "parameter",
    RETURNS_CLAUSE: "return type",
    ROUTINE_OPTION: "routine option",
    ROUTINE_BODY: "routine body",
    TRIGGER_EVENT: "trigger event",
    DECLARE_SECTION: "declarations",
    VAR_DECL: "variable declaration",
    CURSOR_DECL: "cursor declaration",
    EXCEPTION_DECL: "exception declaration",
    TYPE_DECL: "type declaration",
    PRAGMA_DECL: "pragma",
    HANDLER_DECL: "handler declaration",
    SUBPROGRAM: "subprogram",
    EXCEPTION_SECTION: "exception handlers",
    EXCEPTION_HANDLER: "exception handler",
    STMT_LIST: "statements",
    LABEL: "label",

    BLOCK: "block",
    TRY_STMT: "`TRY` block",
    CATCH_BLOCK: "`CATCH` block",
    IF_STMT: "`IF` statement",
    ELSIF_CLAUSE: "`ELSIF` branch",
    ELSE_CLAUSE: "`ELSE` branch",
    WHILE_STMT: "`WHILE` loop",
    LOOP_STMT: "loop",
    FOR_STMT: "`FOR` loop",
    REPEAT_STMT: "`REPEAT` loop",
    CASE_STMT: "`CASE` statement",
    DECLARE_STMT: "`DECLARE` statement",
    SET_STMT: "`SET` statement",
    ASSIGN_STMT: "assignment",
    EXEC_STMT: "`EXECUTE` statement",
    CALL_STMT: "call",
    RETURN_STMT: "`RETURN` statement",
    RAISE_STMT: "`RAISE` statement",
    THROW_STMT: "`THROW` statement",
    PRINT_STMT: "`PRINT` statement",
    GOTO_STMT: "`GOTO` statement",
    EXIT_STMT: "`EXIT` statement",
    CONTINUE_STMT: "`CONTINUE` statement",
    BREAK_STMT: "`BREAK` statement",
    NULL_STMT: "`NULL` statement",
    OPEN_STMT: "`OPEN` statement",
    FETCH_STMT: "`FETCH` statement",
    CLOSE_STMT: "`CLOSE` statement",
    DEALLOCATE_STMT: "`DEALLOCATE` statement",
    COMMIT_STMT: "`COMMIT` statement",
    ROLLBACK_STMT: "`ROLLBACK` statement",
    SAVEPOINT_STMT: "`SAVEPOINT` statement",
    BEGIN_TRANSACTION_STMT: "start of a transaction",
    USE_STMT: "`USE` statement",
    GENERIC_STMT: "statement",
    EMPTY_STMT: "empty statement",

    BINARY_EXPR: "binary expression",
    PREFIX_EXPR: "prefix expression",
    PAREN_EXPR: "parenthesized expression",
    ROW_EXPR: "row",
    EXPR_LIST: "expression list",
    LITERAL: "literal",
    NAME_REF: "name",
    VARIABLE_REF: "variable",
    STAR_EXPR: "`*`",
    CALL_EXPR: "call",
    ARG_LIST: "arguments",
    NAMED_ARG: "named argument",
    OVER_CLAUSE: "`OVER` clause",
    WINDOW_SPEC: "window",
    FILTER_CLAUSE: "`FILTER` clause",
    CASE_EXPR: "`CASE` expression",
    WHEN_CLAUSE: "`WHEN` branch",
    CAST_EXPR: "cast",
    IS_EXPR: "`IS` test",
    IN_EXPR: "`IN` test",
    BETWEEN_EXPR: "`BETWEEN` test",
    LIKE_EXPR: "pattern match",
    EXISTS_EXPR: "`EXISTS` test",
    SUBQUERY: "subquery",
    QUANTIFIED_EXPR: "quantified comparison",
    POSTFIX_CAST: "`::` cast",
    INDEX_EXPR: "subscript",
    COLLATE_EXPR: "collation",
    ATTRIBUTE_EXPR: "attribute",
    ARRAY_EXPR: "array",
    OUTER_JOIN_MARK: "`(+)`",
    INTERVAL_EXPR: "interval",
}

/// Tokens whose text is part of the syntax fingerprint: names, literals and keywords,
/// since keywords can be names too.
pub(crate) const TEXT_KINDS: TokenSet =
    TokenSet::new(&[IDENT, QUOTED_IDENT, VARIABLE, INT, FLOAT, STRING, OPERATOR, SyntaxKind::UNKNOWN])
        .union(ALL_KEYWORDS);

/// Whether a kind is a keyword.
#[must_use]
pub fn is_keyword(kind: SyntaxKind) -> bool {
    (ADD_KW.raw()..=WITH_KW.raw()).contains(&kind.raw())
}

/// Every keyword kind.
pub const ALL_KEYWORDS: TokenSet = keyword_set();

const fn keyword_set() -> TokenSet {
    let mut set = TokenSet::EMPTY;
    let mut raw = ADD_KW.raw();
    while raw <= WITH_KW.raw() {
        set = set.union(TokenSet::new(&[SyntaxKind::new(raw)]));
        raw += 1;
    }
    set
}

/// Every token that can be a name: identifiers, quoted identifiers and keywords.
pub const NAME_TOKENS: TokenSet = TokenSet::new(&[IDENT, QUOTED_IDENT]).union(ALL_KEYWORDS);

/// The keyword kind of a word, in any case.
#[must_use]
pub fn keyword(word: &[u8]) -> Option<SyntaxKind> {
    if !(2..=11).contains(&word.len()) {
        return None;
    }
    let mut buffer = [0u8; 11];
    for (slot, byte) in buffer.iter_mut().zip(word) {
        if !byte.is_ascii_alphabetic() {
            return None;
        }
        *slot = byte.to_ascii_uppercase();
    }
    let upper = &buffer[..word.len()];
    KEYWORDS.binary_search_by(|(k, _)| (*k).cmp(upper)).ok().map(|i| KEYWORDS[i].1)
}

/// Every keyword, in upper case and sorted, for binary search.
const KEYWORDS: &[(&[u8], SyntaxKind)] = &[
    (b"ADD", ADD_KW),
    (b"ALL", ALL_KW),
    (b"ALTER", ALTER_KW),
    (b"AND", AND_KW),
    (b"ANY", ANY_KW),
    (b"AS", AS_KW),
    (b"ASC", ASC_KW),
    (b"BEGIN", BEGIN_KW),
    (b"BETWEEN", BETWEEN_KW),
    (b"BODY", BODY_KW),
    (b"BREAK", BREAK_KW),
    (b"BY", BY_KW),
    (b"CALL", CALL_KW),
    (b"CASE", CASE_KW),
    (b"CAST", CAST_KW),
    (b"CATCH", CATCH_KW),
    (b"CHECK", CHECK_KW),
    (b"CLOSE", CLOSE_KW),
    (b"COLLATE", COLLATE_KW),
    (b"COLUMN", COLUMN_KW),
    (b"COMMIT", COMMIT_KW),
    (b"CONSTRAINT", CONSTRAINT_KW),
    (b"CONTINUE", CONTINUE_KW),
    (b"CREATE", CREATE_KW),
    (b"CROSS", CROSS_KW),
    (b"CURSOR", CURSOR_KW),
    (b"DATABASE", DATABASE_KW),
    (b"DEALLOCATE", DEALLOCATE_KW),
    (b"DECLARE", DECLARE_KW),
    (b"DEFAULT", DEFAULT_KW),
    (b"DELETE", DELETE_KW),
    (b"DESC", DESC_KW),
    (b"DISTINCT", DISTINCT_KW),
    (b"DO", DO_KW),
    (b"DROP", DROP_KW),
    (b"ELSE", ELSE_KW),
    (b"ELSEIF", ELSEIF_KW),
    (b"ELSIF", ELSIF_KW),
    (b"END", END_KW),
    (b"ESCAPE", ESCAPE_KW),
    (b"EXCEPT", EXCEPT_KW),
    (b"EXCEPTION", EXCEPTION_KW),
    (b"EXEC", EXEC_KW),
    (b"EXECUTE", EXECUTE_KW),
    (b"EXISTS", EXISTS_KW),
    (b"EXIT", EXIT_KW),
    (b"FALSE", FALSE_KW),
    (b"FETCH", FETCH_KW),
    (b"FOR", FOR_KW),
    (b"FOREIGN", FOREIGN_KW),
    (b"FROM", FROM_KW),
    (b"FULL", FULL_KW),
    (b"FUNCTION", FUNCTION_KW),
    (b"GOTO", GOTO_KW),
    (b"GRANT", GRANT_KW),
    (b"GROUP", GROUP_KW),
    (b"HANDLER", HANDLER_KW),
    (b"HAVING", HAVING_KW),
    (b"IF", IF_KW),
    (b"IMMEDIATE", IMMEDIATE_KW),
    (b"IN", IN_KW),
    (b"INDEX", INDEX_KW),
    (b"INNER", INNER_KW),
    (b"INSERT", INSERT_KW),
    (b"INTERSECT", INTERSECT_KW),
    (b"INTERVAL", INTERVAL_KW),
    (b"INTO", INTO_KW),
    (b"IS", IS_KW),
    (b"JOIN", JOIN_KW),
    (b"KEY", KEY_KW),
    (b"LANGUAGE", LANGUAGE_KW),
    (b"LEFT", LEFT_KW),
    (b"LIKE", LIKE_KW),
    (b"LIMIT", LIMIT_KW),
    (b"LOOP", LOOP_KW),
    (b"MERGE", MERGE_KW),
    (b"MINUS", MINUS_KW),
    (b"NATURAL", NATURAL_KW),
    (b"NOT", NOT_KW),
    (b"NULL", NULL_KW),
    (b"NULLS", NULLS_KW),
    (b"OFFSET", OFFSET_KW),
    (b"ON", ON_KW),
    (b"OPEN", OPEN_KW),
    (b"OR", OR_KW),
    (b"ORDER", ORDER_KW),
    (b"OUTER", OUTER_KW),
    (b"OVER", OVER_KW),
    (b"PACKAGE", PACKAGE_KW),
    (b"PARTITION", PARTITION_KW),
    (b"PRAGMA", PRAGMA_KW),
    (b"PRIMARY", PRIMARY_KW),
    (b"PRINT", PRINT_KW),
    (b"PROC", PROC_KW),
    (b"PROCEDURE", PROCEDURE_KW),
    (b"PUBLIC", PUBLIC_KW),
    (b"RAISE", RAISE_KW),
    (b"RECURSIVE", RECURSIVE_KW),
    (b"REFERENCES", REFERENCES_KW),
    (b"REPEAT", REPEAT_KW),
    (b"REPLACE", REPLACE_KW),
    (b"RETURN", RETURN_KW),
    (b"RETURNS", RETURNS_KW),
    (b"REVOKE", REVOKE_KW),
    (b"RIGHT", RIGHT_KW),
    (b"ROLLBACK", ROLLBACK_KW),
    (b"SAVEPOINT", SAVEPOINT_KW),
    (b"SCHEMA", SCHEMA_KW),
    (b"SELECT", SELECT_KW),
    (b"SEQUENCE", SEQUENCE_KW),
    (b"SET", SET_KW),
    (b"SOME", SOME_KW),
    (b"TABLE", TABLE_KW),
    (b"THEN", THEN_KW),
    (b"THROW", THROW_KW),
    (b"TO", TO_KW),
    (b"TOP", TOP_KW),
    (b"TRAN", TRAN_KW),
    (b"TRANSACTION", TRANSACTION_KW),
    (b"TRIGGER", TRIGGER_KW),
    (b"TRUE", TRUE_KW),
    (b"TRUNCATE", TRUNCATE_KW),
    (b"TRY", TRY_KW),
    (b"TYPE", TYPE_KW),
    (b"UNION", UNION_KW),
    (b"UNIQUE", UNIQUE_KW),
    (b"UNTIL", UNTIL_KW),
    (b"UPDATE", UPDATE_KW),
    (b"USE", USE_KW),
    (b"USING", USING_KW),
    (b"VALUES", VALUES_KW),
    (b"VIEW", VIEW_KW),
    (b"WHEN", WHEN_KW),
    (b"WHERE", WHERE_KW),
    (b"WHILE", WHILE_KW),
    (b"WINDOW", WINDOW_KW),
    (b"WITH", WITH_KW),
];
