use tx0_c::kind::{
    AMP2, ASSIGN_EXPR, BANG, BINARY_EXPR, CAST_EXPR, CONDITIONAL_EXPR, DO_STMT, EQ, FOR_STMT, IF_STMT,
    INDEX_EXPR, INIT_DECLARATOR, LITERAL, MINUS, PAREN_EXPR, PIPE2, PREFIX_EXPR, STAR, WHILE_STMT,
};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;

use super::parts::relational;
use super::{as_written, info, library_function};
use crate::facts::{constant, function_of};
use crate::scope::{Decl, DeclKind, Scopes};
use crate::syntax::{Call, declarator_name, operation, same_tokens, unparen};

/// `fgets(line, sizeof line, f); line[strlen(line) - 1] = '\0';`, as code that strips the
/// newline `fgets` keeps often says: if the string is empty, its length minus one is -1, or
/// the largest `size_t`, and the code reads or writes the byte before the buffer. `fgets`
/// gives an empty string when the line starts with a zero byte, so whoever writes the input
/// decides. `strcspn(line, "\n")` finds the newline without that edge.
///
/// The string must have been filled by `fgets` last before the index in the function, as
/// far as the functions of the C library that write strings and are given it show. The index must be
/// `strlen(s) - 1` of the string `s` it indexes, or a variable that was last given
/// `strlen(s)` before it. A test of that length, of the variable, of `s[0]` or of `*s`
/// anywhere before the index in the function counts as a check that the string is not
/// empty, and so does a condition around the index that gives the string to another
/// function, as `strstr(s, "x")` does.
pub(crate) struct LastCharacterOfEmptyString(RuleInfo);

impl LastCharacterOfEmptyString {
    pub(crate) fn new() -> Self {
        Self(info(
            "last-character-of-empty-string",
            Tier::Recommended,
            Level::Warning,
            &["bug", "security", "cwe-787"],
            "a string is indexed at its length minus one, which is before its start when it is empty",
        ))
    }
}

impl Default for LastCharacterOfEmptyString {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for LastCharacterOfEmptyString {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[INDEX_EXPR]).text(&["strlen"])
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text_has("strlen") {
            return;
        }
        let scopes = Scopes::of(cx);
        let found: Vec<_> = cx.nodes_of(INDEX_EXPR).collect();
        for index_expr in found {
            let (Some(string), Some(index)) = (index_expr.first_child(), index_expr.children().nth(1)) else {
                continue;
            };
            let index = unparen(index);
            let Some(op) = operation(index).filter(|o| index.kind() == BINARY_EXPR && o.op() == MINUS) else {
                continue;
            };
            if unparen(op.right).kind() != LITERAL || constant(op.right) != Some(1) {
                continue;
            }
            if unparen(string).kind() == LITERAL {
                continue;
            }
            let Some(function) = function_of(index_expr) else { continue };
            let length = unparen(op.left);
            let variable = if measures(&scopes, length, string) {
                None
            } else if let Some(decl) = scopes.decl_of(length).filter(|d| d.kind == DeclKind::Local) {
                if !last_set_to_length(&scopes, function, index_expr, decl, string) {
                    continue;
                }
                Some(decl)
            } else {
                continue;
            };
            if !read_by_fgets(&scopes, function, index_expr, string)
                || tested_before(&scopes, function, index_expr, string, variable)
                || !as_written(&scopes, index_expr)
            {
                continue;
            }
            let shown = cx.one_line(string);
            cx.report(
                index_expr,
                format!(
                    "`{shown}` is indexed at its length minus one, which is before its start if it is empty"
                ),
            )
            .note("test that the string is not empty first")
            .emit();
        }
    }
}

/// Whether an expression is `strlen(string)` with the C library's `strlen`.
fn measures(scopes: &Scopes<'_>, expr: SyntaxNode<'_>, string: SyntaxNode<'_>) -> bool {
    let Some(call) = Call::of(unparen(expr)) else { return false };
    call.name() == b"strlen"
        && library_function(scopes, b"strlen")
        && call.arguments().is_some_and(|a| a.len() == 1 && same_tokens(unparen(a[0]), unparen(string)))
}

/// Whether the last change of a variable before a node in the function gives it
/// `strlen(string)`, by an initializer or a plain assignment.
fn last_set_to_length(
    scopes: &Scopes<'_>,
    function: SyntaxNode<'_>,
    before: SyntaxNode<'_>,
    decl: Decl<'_>,
    string: SyntaxNode<'_>,
) -> bool {
    let end = before.text_range().start;
    let mut last: Option<bool> = None;
    for node in function.descendants().take_while(|n| n.text_range().start < end) {
        if node.kind() == INIT_DECLARATOR {
            let named = node.first_child().and_then(declarator_name).and_then(|n| scopes.declared(n));
            if named == Some(decl) {
                last = Some(node.children().nth(1).is_some_and(|v| measures(scopes, v, string)));
            }
        } else if crate::facts::changes(scopes, node, decl) && changes_itself(scopes, node, decl) {
            let plain = node.kind() == ASSIGN_EXPR && node.child_token(EQ).is_some();
            last = Some(plain && operation(node).is_some_and(|o| measures(scopes, o.right, string)));
        }
    }
    last == Some(true)
}

/// Whether a node is itself the change of a variable, not an expression around it.
fn changes_itself(scopes: &Scopes<'_>, node: SyntaxNode<'_>, decl: Decl<'_>) -> bool {
    let kind = node.kind();
    (kind == ASSIGN_EXPR || kind == PREFIX_EXPR || kind == tx0_c::kind::POSTFIX_EXPR)
        && node.first_child().map(unparen).is_some_and(|t| scopes.decl_of(t) == Some(decl))
}

/// Whether something before the node in the function tests the length of the string, the
/// variable that holds it, or the first character of the string.
fn tested_before(
    scopes: &Scopes<'_>,
    function: SyntaxNode<'_>,
    node: SyntaxNode<'_>,
    string: SyntaxNode<'_>,
    variable: Option<Decl<'_>>,
) -> bool {
    let end = node.text_range().start;
    let string = unparen(string);
    if inspected_around(node, string) {
        return true;
    }
    function.descendants().take_while(|n| n.text_range().start < end).any(|n| {
        let about = measures(scopes, n, string)
            || variable.is_some_and(|d| scopes.decl_of(n) == Some(d))
            || first_character(n, string);
        about && tested(n)
    })
}

/// Whether a condition of an `if` or loop around the node gives the string to a function
/// other than `strlen` and `fgets`, which looks at its contents, as `strstr` or `memcmp`
/// do, and may find them not empty.
fn inspected_around(node: SyntaxNode<'_>, string: SyntaxNode<'_>) -> bool {
    node.ancestors()
        .filter(|a| [IF_STMT, WHILE_STMT].contains(&a.kind()))
        .filter_map(|a| a.children().find(|c| !crate::syntax::is_statement(c.kind())))
        .filter(|condition| !node.ancestors().any(|a| a == *condition))
        .any(|condition| {
            condition.descendants().filter_map(Call::of).any(|c| {
                c.name() != b"strlen"
                    && c.name() != b"fgets"
                    && c.arguments().is_some_and(|a| a.iter().any(|x| same_tokens(unparen(*x), string)))
            })
        })
}

/// Whether an expression is `string[0]` or `*string`.
fn first_character(expr: SyntaxNode<'_>, string: SyntaxNode<'_>) -> bool {
    let kind = expr.kind();
    if kind == INDEX_EXPR {
        return expr.first_child().is_some_and(|b| same_tokens(unparen(b), string))
            && expr.children().nth(1).is_some_and(|i| constant(i) == Some(0));
    }
    kind == PREFIX_EXPR
        && expr.child_token(STAR).is_some()
        && expr.first_child().is_some_and(|b| same_tokens(unparen(b), string))
}

/// Whether the value of an expression decides something: it is compared, negated, an
/// operand of `&&` or `||`, or the condition of a statement or conditional expression.
fn tested(expr: SyntaxNode<'_>) -> bool {
    let mut node = expr;
    while let Some(parent) = node.parent() {
        let kind = parent.kind();
        if kind == PAREN_EXPR || kind == CAST_EXPR {
            node = parent;
            continue;
        }
        if kind == BINARY_EXPR {
            return operation(parent).is_some_and(|o| {
                let op = o.op();
                relational(op)
                    || op == tx0_c::kind::EQ2
                    || op == tx0_c::kind::NEQ
                    || op == AMP2
                    || op == PIPE2
            });
        }
        if kind == PREFIX_EXPR {
            return parent.child_token(BANG).is_some();
        }
        if kind == CONDITIONAL_EXPR {
            return parent.first_child() == Some(node);
        }
        if kind == IF_STMT || kind == WHILE_STMT || kind == DO_STMT {
            return !crate::syntax::is_statement(node.kind());
        }
        if kind == FOR_STMT {
            return super::parts::for_parts(parent).is_some_and(|p| p.condition == Some(node));
        }
        return false;
    }
    false
}

/// Functions of the C library that write a string into their first argument.
const WRITERS: &[&[u8]] = &[
    b"fgets",
    b"strcpy",
    b"strncpy",
    b"strcat",
    b"strncat",
    b"sprintf",
    b"snprintf",
    b"vsprintf",
    b"vsnprintf",
    b"memcpy",
    b"memmove",
    b"memset",
    b"strlcpy",
    b"strlcat",
];

/// Whether the last call before a node in the function that writes into the string, as
/// its first argument, is `fgets`, and nothing assigns the string after it.
fn read_by_fgets(
    scopes: &Scopes<'_>,
    function: SyntaxNode<'_>,
    node: SyntaxNode<'_>,
    string: SyntaxNode<'_>,
) -> bool {
    let end = node.text_range().start;
    let string = unparen(string);
    let mut fgets = false;
    for n in function.descendants().take_while(|n| n.text_range().start < end) {
        if let Some(call) = Call::of(n) {
            let writes = WRITERS.contains(&call.name());
            if writes
                && call
                    .arguments()
                    .and_then(|a| a.first().copied())
                    .is_some_and(|a| same_tokens(unparen(a), string))
            {
                fgets = call.name() == b"fgets" && library_function(scopes, b"fgets");
            }
        } else if n.kind() == ASSIGN_EXPR && n.first_child().is_some_and(|t| same_tokens(unparen(t), string))
        {
            fgets = false;
        }
    }
    fgets
}
