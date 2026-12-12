//! Questions about JavaScript and TypeScript syntax that several rules ask.

use std::cell::RefCell;

use tx0_rule::Context;

use crate::scope::{BindingKind, Scopes, Target, index_u32};
use tx0_syntax::{Element, NodeId, SyntaxKind, SyntaxNode, SyntaxToken, SyntaxTree, shape};
use tx0_ts::kind::{
    ARG_LIST, ARRAY_EXPR, ARROW_FUNCTION, ASSIGN_EXPR, ASYNC_KW, AWAIT_EXPR, BANG, BIGINT, BINARY_EXPR,
    BLOCK, BREAK_STMT, CALL_EXPR, CASE_CLAUSE, CATCH_CLAUSE, CLASS_BODY, CLASS_EXPR, COLON, COMMA,
    COMPUTED_NAME, CONSTRUCTOR, CONTINUE_STMT, DEFAULT_CLAUSE, DELETE_KW, DO_STMT, EQ, EXPR_STMT, FALSE_KW,
    FINALLY_CLAUSE, FOR_IN_STMT, FOR_OF_STMT, FOR_STMT, FUNCTION_DECL, FUNCTION_EXPR, GET_ACCESSOR, IDENT,
    IF_STMT, IMPORT_CALL, LABELED_STMT, LITERAL, MEMBER_EXPR, METHOD, MINUS, MINUS2, MODULE_BLOCK, NAME,
    NAME_REF, NEW_EXPR, NO_SUBST_TEMPLATE, NULL_KW, NUMBER, OBJECT_EXPR, PARAM_LIST, PAREN_EXPR, PLUS2,
    POSTFIX_EXPR, PREFIX_EXPR, PROPERTY_DECL, QUESTION, QUESTION_DOT, REGEX, RETURN_STMT, SEMICOLON,
    SET_ACCESSOR, SOURCE_FILE, STAR, STATIC_BLOCK, STRING, SWITCH_STMT, TAGGED_TEMPLATE_EXPR, TEMPLATE_EXPR,
    THIS_EXPR, THROW_STMT, TRUE_KW, TRY_STMT, TYPE_ANNOTATION, TYPE_PARAMS, WHILE_STMT, YIELD_EXPR,
};

pub(crate) use tx0_syntax::shape::same_tokens;

/// Whether an import or export declaration brings in types only, as `import type` does, and
/// Flow's `import typeof`: the module is not loaded for it.
pub(crate) fn type_only_import(decl: SyntaxNode<'_>) -> bool {
    decl.child_tokens()
        .nth(1)
        .is_some_and(|t| t.kind() == tx0_ts::kind::TYPE_KW || t.kind() == tx0_ts::kind::TYPEOF_KW)
}

/// An expression without the parentheses around it.
pub(crate) fn unparen(node: SyntaxNode<'_>) -> SyntaxNode<'_> {
    shape::innermost(node, PAREN_EXPR)
}

/// Nodes whose body runs as a function of its own, later or never, rather than as part of
/// the code around it. Class field initializers and static blocks count, since they run
/// when the class is instantiated or defined.
pub(crate) const FUNCTIONS: [SyntaxKind; 9] = [
    FUNCTION_DECL,
    FUNCTION_EXPR,
    ARROW_FUNCTION,
    METHOD,
    CONSTRUCTOR,
    GET_ACCESSOR,
    SET_ACCESSOR,
    STATIC_BLOCK,
    PROPERTY_DECL,
];

/// Statements that repeat their body.
pub(crate) const LOOPS: [SyntaxKind; 5] = [FOR_STMT, FOR_IN_STMT, FOR_OF_STMT, WHILE_STMT, DO_STMT];

/// A hash of the tokens [`same_tokens`] compares: nodes with the same tokens have the same
/// hash, so nodes can be grouped by it and compared only within a group.
pub(crate) fn tokens_hash(n: SyntaxNode<'_>) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut hasher = std::hash::DefaultHasher::new();
    for token in n.tokens().filter(|t| !t.text().is_empty()) {
        token.kind().hash(&mut hasher);
        token.text().hash(&mut hasher);
    }
    hasher.finish()
}

/// Whether evaluating the expression twice may give two different values or have effects:
/// it calls, constructs, awaits, yields, assigns, increments or deletes something, or
/// creates a new object, array, function, class or regular expression, which is never the
/// same as one created before.
pub(crate) fn may_vary(expr: SyntaxNode<'_>) -> bool {
    expr.descendants().any(|n| {
        let kind = n.kind();
        [
            CALL_EXPR,
            NEW_EXPR,
            AWAIT_EXPR,
            YIELD_EXPR,
            ASSIGN_EXPR,
            TAGGED_TEMPLATE_EXPR,
            IMPORT_CALL,
            OBJECT_EXPR,
            ARRAY_EXPR,
            FUNCTION_EXPR,
            ARROW_FUNCTION,
            CLASS_EXPR,
        ]
        .contains(&kind)
            || (kind == LITERAL && n.child_token(REGEX).is_some())
            || ((kind == PREFIX_EXPR || kind == POSTFIX_EXPR)
                && n.child_tokens().any(|t| [PLUS2, MINUS2, DELETE_KW].contains(&t.kind())))
    })
}

/// Whether the expression reads a variable, as opposed to being made of constants only.
pub(crate) fn has_name(expr: SyntaxNode<'_>) -> bool {
    expr.descendants().any(|n| n.kind() == NAME_REF)
}

/// A binary expression or an assignment, taken apart. The operator can be several adjacent
/// tokens, as `>` `>` `=` for `>>=`, and is given as its text.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Operation<'a> {
    pub(crate) left: SyntaxNode<'a>,
    pub(crate) operator: &'a str,
    /// The first token of the operator.
    pub(crate) token: SyntaxToken<'a>,
    pub(crate) right: SyntaxNode<'a>,
}

/// The parts of a `BINARY_EXPR` or `ASSIGN_EXPR`.
pub(crate) fn operation(expr: SyntaxNode<'_>) -> Option<Operation<'_>> {
    if expr.kind() != BINARY_EXPR && expr.kind() != ASSIGN_EXPR {
        return None;
    }
    let mut elements = expr.elements();
    let left = elements.next()?.into_node()?;
    let first = elements.next()?.into_token()?;
    let mut last = first;
    let right = loop {
        match elements.next()? {
            Element::Token(token) => last = token,
            Element::Node(node) => break node,
        }
    };
    if elements.next().is_some() {
        return None;
    }
    let range = tx0_syntax::TextRange::new(first.text_range().start, last.text_range().end);
    let operator = expr.tree().text_str(range)?;
    Some(Operation { left, operator, token: first, right })
}

/// The name token of a class member, object literal member or property: the last token
/// before its parameters, type, value or end, after any modifiers. `None` for a computed
/// name.
pub(crate) fn member_name_token(member: SyntaxNode<'_>) -> Option<SyntaxToken<'_>> {
    let mut name = None;
    for element in member.elements() {
        match element {
            Element::Node(node)
                if [PARAM_LIST, TYPE_PARAMS, TYPE_ANNOTATION, BLOCK].contains(&node.kind()) =>
            {
                break;
            }
            Element::Node(node) if node.kind() == COMPUTED_NAME => return None,
            Element::Node(_) => {}
            Element::Token(token) if [QUESTION, BANG, EQ, SEMICOLON, COLON].contains(&token.kind()) => break,
            Element::Token(token) if token.kind() == STAR => {}
            Element::Token(token) => name = Some(token),
        }
    }
    name
}

/// A property name as the key it stands for: names and strings by their text, and
/// integers by their digits. `None` for other numbers, whose conversion to a key is not
/// computed here.
pub(crate) fn key_text(name: SyntaxToken<'_>) -> Option<String> {
    let text = name.text();
    match name.kind() {
        k if k == STRING => token_string_value(name),
        k if k == NUMBER => {
            let value = number_value(text)?;
            if value.fract() != 0.0 || value.abs() >= 1e21 {
                return None;
            }
            Some(if value == 0.0 { "0".to_owned() } else { format!("{value}") })
        }
        _ => name.text_str().map(str::to_owned),
    }
}

/// The positions of the holes in an array literal, which shift the elements after them.
pub(crate) fn holes(array: SyntaxNode<'_>) -> Vec<usize> {
    let mut out = Vec::new();
    let mut index = 0;
    let mut expect_element = true;
    for element in array.elements() {
        match element {
            Element::Node(_) => {
                index += 1;
                expect_element = false;
            }
            Element::Token(t) if t.kind() == COMMA => {
                if expect_element {
                    out.push(index);
                    index += 1;
                }
                expect_element = true;
            }
            Element::Token(_) => {}
        }
    }
    out
}

/// Whether a node is part of a statement the parser had to recover around: one that
/// contains a syntax error or comes right after one. Such a statement may not be what the
/// author wrote, as when a syntax the parser does not know is read as several statements.
pub(crate) fn recovered(node: SyntaxNode<'_>) -> bool {
    thread_local! {
        /// The answers for the tree last asked about, by its id.
        static RECOVERED: RefCell<(u64, Vec<bool>)> = const { RefCell::new((0, Vec::new())) };
    }
    // The parser records an error for every error node, so a tree without errors has none.
    let tree = node.tree();
    if tree.errors().is_empty() {
        return false;
    }
    // Rules ask about many nodes of one tree, and walking up to the statement and through
    // it for each would take time quadratic in the size of a statement, which broken or
    // generated code can make huge. So the answer for every node of the tree is worked out
    // once, in one pass, and kept for the tree last asked about.
    RECOVERED.with_borrow_mut(|(id, answers)| {
        if *id != tree.id() || answers.len() != tree.nodes().len() {
            *answers = recovered_nodes(tree);
            *id = tree.id();
        }
        answers[node.id().index()]
    })
}

/// For each node of a tree, whether it is part of a statement the parser recovered around:
/// the statement is the node or its nearest ancestor that is directly in a statement list,
/// and it was recovered around if it contains an ERROR node or follows one.
fn recovered_nodes(tree: &SyntaxTree) -> Vec<bool> {
    const LISTS: [SyntaxKind; 5] = [BLOCK, SOURCE_FILE, MODULE_BLOCK, CASE_CLAUSE, DEFAULT_CLAUSE];
    let nodes = tree.nodes();
    let count = nodes.len();
    // The number of ERROR nodes before each node in preorder, so that the count in a
    // subtree is one subtraction.
    let mut errors_before = Vec::with_capacity(count + 1);
    let mut errors = 0u32;
    for node in nodes {
        errors_before.push(errors);
        errors += u32::from(node.kind == SyntaxKind::ERROR);
    }
    errors_before.push(errors);
    // Nodes come in preorder, so a node's parent and earlier siblings come before it, and
    // so does what is worked out for them.
    let mut statement = vec![u32::MAX; count];
    let mut last_child = vec![u32::MAX; count];
    let mut previous_sibling = vec![u32::MAX; count];
    let mut answers = vec![false; count];
    for id in 0..count {
        let node = tree.node(NodeId(index_u32(id)));
        let Some(parent) = node.parent() else { continue };
        let p = parent.id().index();
        previous_sibling[id] = last_child[p];
        last_child[p] = index_u32(id);
        if LISTS.contains(&parent.kind()) {
            statement[id] = index_u32(id);
            let end = nodes[id].subtree_end as usize;
            let after_error = previous_sibling[id] != u32::MAX
                && nodes[previous_sibling[id] as usize].kind == SyntaxKind::ERROR;
            answers[id] = errors_before[end] > errors_before[id] || after_error;
        } else {
            statement[id] = statement[p];
            answers[id] = statement[p] != u32::MAX && answers[statement[p] as usize];
        }
    }
    answers
}

/// The statements directly in a block, file, namespace body or `case` clause.
pub(crate) fn statements(node: SyntaxNode<'_>) -> impl Iterator<Item = SyntaxNode<'_>> {
    let skip = usize::from(node.kind() == CASE_CLAUSE);
    let list = [BLOCK, SOURCE_FILE, MODULE_BLOCK, CASE_CLAUSE, DEFAULT_CLAUSE].contains(&node.kind());
    node.children().skip(skip).filter(move |_| list)
}

/// The value of a literal that is the same wherever it appears.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Constant {
    Number(f64),
    String(String),
    /// A bigint, as its decimal digits.
    BigInt(String),
    Bool(bool),
    Null,
}

/// A [`Constant`] as a key of a hash set or map that agrees with `==` on constants: numbers
/// by their bits with -0 turned into 0. NaN equals nothing and has no key.
#[derive(PartialEq, Eq, Hash)]
pub(crate) enum ConstantKey {
    Number(u64),
    String(String),
    BigInt(String),
    Bool(bool),
    Null,
}

impl Constant {
    /// The key of the constant in a hash set, `None` for NaN.
    pub(crate) fn into_key(self) -> Option<ConstantKey> {
        Some(match self {
            Self::Number(n) if n.is_nan() => return None,
            // Adding 0 turns -0 into 0 and leaves every other number as it is.
            Self::Number(n) => ConstantKey::Number((n + 0.0).to_bits()),
            Self::String(s) => ConstantKey::String(s),
            Self::BigInt(s) => ConstantKey::BigInt(s),
            Self::Bool(b) => ConstantKey::Bool(b),
            Self::Null => ConstantKey::Null,
        })
    }
    /// The name of the type, as `typeof` gives it.
    pub(crate) fn type_name(&self) -> &'static str {
        match self {
            Self::Number(_) => "number",
            Self::String(_) => "string",
            Self::BigInt(_) => "bigint",
            Self::Bool(_) => "boolean",
            Self::Null => "object",
        }
    }
}

/// The value of a number, string, bigint, boolean or `null` literal, of a template without
/// substitutions, or of a negated number. `None` for anything else, and for literals whose
/// value is not known here, such as strings with malformed escapes.
pub(crate) fn constant(expr: SyntaxNode<'_>) -> Option<Constant> {
    let expr = unparen(expr);
    let kind = expr.kind();
    if kind == PREFIX_EXPR {
        let mut elements = expr.elements();
        let minus = elements.next()?.into_token()?.kind() == MINUS;
        let operand = unparen(elements.next()?.into_node()?);
        return match (minus, constant(operand)?) {
            (true, Constant::Number(n)) if operand.kind() == LITERAL => Some(Constant::Number(-n)),
            _ => None,
        };
    }
    if kind == TEMPLATE_EXPR {
        let token = expr.first_token().filter(|t| t.kind() == NO_SUBST_TEMPLATE)?;
        return token_string_value(token).map(Constant::String);
    }
    if kind != LITERAL {
        return None;
    }
    let token = expr.first_token()?;
    match token.kind() {
        k if k == NUMBER => number_value(token.text()).map(Constant::Number),
        k if k == STRING => token_string_value(token).map(Constant::String),
        k if k == BIGINT => bigint_value(token.text()).map(Constant::BigInt),
        k if k == TRUE_KW => Some(Constant::Bool(true)),
        k if k == FALSE_KW => Some(Constant::Bool(false)),
        k if k == NULL_KW => Some(Constant::Null),
        _ => None,
    }
}

/// The digits of a numeric literal without separators, and its radix. Legacy octal
/// literals such as `017` have radix 8.
pub(crate) fn number_digits(text: &[u8]) -> (String, u32) {
    let text: String = if text.is_ascii() {
        text.iter().filter(|&&b| b != b'_').map(|&b| char::from(b)).collect()
    } else {
        String::from_utf8_lossy(text).chars().filter(|&c| c != '_').collect()
    };
    let lower = text.to_ascii_lowercase();
    match lower.get(..2) {
        Some("0x") => (lower[2..].to_owned(), 16),
        Some("0o") => (lower[2..].to_owned(), 8),
        Some("0b") => (lower[2..].to_owned(), 2),
        _ if lower.len() > 1
            && lower.starts_with('0')
            && lower.bytes().all(|b| (b'0'..=b'7').contains(&b)) =>
        {
            (lower[1..].to_owned(), 8)
        }
        _ => (lower, 10),
    }
}

/// The value of a numeric literal, rounded to a double as JavaScript rounds it.
pub(crate) fn number_value(text: &[u8]) -> Option<f64> {
    let (digits, radix) = number_digits(text);
    if radix == 10 {
        return digits.parse().ok();
    }
    // Rounding the leading 64 bits and scaling is exact for every literal below 2^64 and
    // close enough above it for comparisons of values, which is all this is used for.
    let mut value = 0f64;
    for digit in digits.chars() {
        value = value * f64::from(radix) + f64::from(digit.to_digit(radix)?);
    }
    Some(value)
}

fn bigint_value(text: &[u8]) -> Option<String> {
    let text = text.strip_suffix(b"n")?;
    let (digits, radix) = number_digits(text);
    if radix == 10 {
        let trimmed = digits.trim_start_matches('0');
        return Some(if trimmed.is_empty() { "0".to_owned() } else { trimmed.to_owned() });
    }
    u128::from_str_radix(&digits, radix).ok().map(|n| n.to_string())
}

/// Whether the file imports a module that `wanted` accepts, by its specifier: with
/// `import`, `export ... from` or `require`. Rules for a framework check this first, so
/// that code of the same shape for another library is left alone.
pub(crate) fn imports_module(cx: &Context<'_>, wanted: impl Fn(&str) -> bool) -> bool {
    use tx0_ts::kind::{EXPORT_DECL, IMPORT_DECL, STRING};
    let declared = cx
        .nodes_of(IMPORT_DECL)
        .chain(cx.nodes_of(EXPORT_DECL))
        .filter_map(|d| d.child_token(STRING))
        .any(|s| string_value(s.text()).is_some_and(|spec| wanted(&spec)));
    declared
        || cx.nodes_of(CALL_EXPR).any(|call| {
            call.first_child().is_some_and(|callee| callee.text() == b"require")
                && call
                    .child(ARG_LIST)
                    .and_then(tx0_syntax::SyntaxNode::first_child)
                    .and_then(tx0_syntax::SyntaxNode::first_token)
                    .is_some_and(|t| {
                        t.kind() == STRING && string_value(t.text()).is_some_and(|spec| wanted(&spec))
                    })
        })
}

/// Whether a module specifier names React or a library built on it, such as `react`,
/// `react-dom/client` or `preact/hooks`.
pub(crate) fn react_module(spec: &str) -> bool {
    let package = spec.split('/').next().unwrap_or("");
    matches!(package, "react" | "react-dom" | "react-native" | "preact" | "next")
        || package.starts_with("react-")
}

/// The value of a string literal or of a template without substitutions, given with its
/// quotes, with escapes interpreted. `None` if an escape is malformed or stands for half
/// of a surrogate pair.
pub(crate) fn string_value(token: &[u8]) -> Option<String> {
    string_text_value(std::str::from_utf8(token).ok()?)
}

/// [`string_value`] of a token, whose text the tree has as a string already.
pub(crate) fn token_string_value(token: SyntaxToken<'_>) -> Option<String> {
    string_text_value(token.text_str()?)
}

fn string_text_value(text: &str) -> Option<String> {
    let body = text.get(1..text.len().checked_sub(1)?)?;
    let mut out = String::with_capacity(body.len());
    let mut chars = body.chars().peekable();
    while let Some(c) = chars.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        let escape = chars.next()?;
        let value = match escape {
            'n' => '\n',
            't' => '\t',
            'r' => '\r',
            'b' => '\u{8}',
            'f' => '\u{c}',
            'v' => '\u{b}',
            '0' if !chars.peek().is_some_and(char::is_ascii_digit) => '\0',
            '0'..='9' => return None,
            // A backslash before a line end continues the string on the next line.
            '\r' => {
                if chars.peek() == Some(&'\n') {
                    chars.next();
                }
                continue;
            }
            '\n' | '\u{2028}' | '\u{2029}' => continue,
            'x' => {
                let digits: String = [chars.next()?, chars.next()?].iter().collect();
                char::from_u32(u32::from_str_radix(&digits, 16).ok()?)?
            }
            'u' => {
                let code = if chars.peek() == Some(&'{') {
                    chars.next();
                    let digits: String = chars.by_ref().take_while(|&c| c != '}').collect();
                    u32::from_str_radix(&digits, 16).ok()?
                } else {
                    let digits: String = (0..4).filter_map(|_| chars.next()).collect();
                    if digits.len() != 4 {
                        return None;
                    }
                    u32::from_str_radix(&digits, 16).ok()?
                };
                char::from_u32(code)?
            }
            other => other,
        };
        out.push(value);
    }
    Some(out)
}

/// Whether running a statement can end other than by leaving it with `return`, `throw`,
/// `break` or `continue`, so that the code after it runs. Calls are assumed to return,
/// except those of functions named for not returning: see [`never_returns`].
pub(crate) fn completes(stmt: SyntaxNode<'_>) -> bool {
    let kind = stmt.kind();
    if [RETURN_STMT, THROW_STMT, BREAK_STMT, CONTINUE_STMT].contains(&kind) {
        return false;
    }
    if kind == EXPR_STMT {
        return !stmt.first_child().is_some_and(never_returns);
    }
    if kind == BLOCK {
        return statements(stmt).all(completes);
    }
    if kind == IF_STMT {
        // An `else if` chain nests each `if` in the one before, so it is followed in a loop:
        // recursion would take a frame per branch.
        let mut link = stmt;
        loop {
            let branches: Vec<SyntaxNode<'_>> = link.children().skip(1).collect();
            let Some((&last, others)) = branches.split_last().filter(|_| branches.len() >= 2) else {
                return true;
            };
            if others.iter().any(|b| completes(*b)) {
                return true;
            }
            if last.kind() != IF_STMT {
                return completes(last);
            }
            link = last;
        }
    }
    if kind == TRY_STMT {
        if stmt.child(FINALLY_CLAUSE).and_then(|f| f.child(BLOCK)).is_some_and(|b| !completes(b)) {
            return false;
        }
        let try_block = stmt.child(BLOCK).is_none_or(completes);
        let catch = stmt
            .children()
            .filter(|c| c.kind() == CATCH_CLAUSE)
            .any(|c| c.child(BLOCK).is_none_or(completes));
        return try_block || catch;
    }
    if kind == SWITCH_STMT {
        let clauses: Vec<SyntaxNode<'_>> =
            stmt.children().filter(|c| c.kind() == CASE_CLAUSE || c.kind() == DEFAULT_CLAUSE).collect();
        let has_default = clauses.iter().any(|c| c.kind() == DEFAULT_CLAUSE);
        let last_ends = clauses.last().is_some_and(|c| !statements(*c).all(completes));
        return !has_default || !last_ends || breaks_out_of(stmt, None);
    }
    if kind == LABELED_STMT {
        let label = stmt.first_child().map(tx0_syntax::SyntaxNode::text);
        let body = stmt.children().nth(1);
        return body.is_none_or(completes) || label.is_some_and(|l| breaks_out_of(stmt, Some(l)));
    }
    if kind == WHILE_STMT || kind == FOR_STMT {
        let forever = if kind == WHILE_STMT {
            stmt.first_child().is_some_and(|c| constant(c) == Some(Constant::Bool(true)))
        } else {
            for_without_condition(stmt)
        };
        return !forever || breaks_out_of(stmt, None);
    }
    true
}

/// Whether an expression is a call of a function whose name says that it never returns:
/// one starting with `throw`, as `throwError`, the conventional `fail`, `unreachable`,
/// `assertNever`, `assertExhaustive` and `assertUnreachable`, and `process.exit`.
pub(crate) fn never_returns(expr: SyntaxNode<'_>) -> bool {
    let expr = unparen(expr);
    let Some(callee) = expr.first_child().filter(|_| expr.kind() == CALL_EXPR) else { return false };
    let Some(name) = callee.last_token().filter(|t| t.kind() == IDENT).map(SyntaxToken::text) else {
        return false;
    };
    if callee.kind() == MEMBER_EXPR && name == b"exit" {
        return callee.first_child().is_some_and(|o| o.kind() == NAME_REF && o.text() == b"process");
    }
    name.starts_with(b"throw")
        || [&b"fail"[..], b"unreachable", b"assertNever", b"assertExhaustive", b"assertUnreachable"]
            .contains(&name)
}

/// Whether a `for` statement has no condition, as in `for (;;)`.
fn for_without_condition(stmt: SyntaxNode<'_>) -> bool {
    let mut semicolons = 0;
    for element in stmt.elements() {
        match element {
            Element::Token(t) if t.kind() == SEMICOLON => {
                semicolons += 1;
                if semicolons == 2 {
                    return true;
                }
            }
            Element::Node(_) if semicolons == 1 => return false,
            _ => {}
        }
    }
    false
}

/// Whether a `break` inside `target` leaves it: an unlabeled one that is not inside a
/// nested loop or `switch`, or one with the given label.
fn breaks_out_of(target: SyntaxNode<'_>, label: Option<&[u8]>) -> bool {
    target.descendants().filter(|n| n.kind() == BREAK_STMT).any(|brk| {
        let own = brk.first_child().map(tx0_syntax::SyntaxNode::text);
        let mut inside = brk.ancestors().take_while(|a| *a != target);
        match (own, label) {
            (Some(own), Some(label)) => own == label && !inside.any(|a| FUNCTIONS.contains(&a.kind())),
            (None, None) => !inside.any(|a| {
                FUNCTIONS.contains(&a.kind()) || LOOPS.contains(&a.kind()) || a.kind() == SWITCH_STMT
            }),
            _ => false,
        }
    })
}

/// Whether `node` is inside a function nested in `outer`, which then is not the code that
/// runs it.
pub(crate) fn in_nested_function(node: SyntaxNode<'_>, outer: SyntaxNode<'_>) -> bool {
    node.ancestors().take_while(|a| *a != outer).any(|a| FUNCTIONS.contains(&a.kind()))
}

/// The span of a token, to report a finding on a keyword or name rather than on a node.
pub(crate) fn token_span(token: SyntaxToken<'_>) -> tx0_diagnostics::Span {
    let range = token.text_range();
    tx0_diagnostics::Span::new(range.start, range.end)
}

/// The text of a token as a string, empty if it is not UTF-8.
pub(crate) fn token_str(token: SyntaxToken<'_>) -> &str {
    token.text_str().unwrap_or("")
}

/// The callee of a call, without parentheses.
pub(crate) fn callee(call: SyntaxNode<'_>) -> Option<SyntaxNode<'_>> {
    if call.kind() == NEW_EXPR {
        return call.first_child().map(unparen);
    }
    call.first_child().filter(|_| call.kind() == CALL_EXPR).map(unparen)
}

/// The arguments of a call or `new` expression.
pub(crate) fn arguments(call: SyntaxNode<'_>) -> Vec<SyntaxNode<'_>> {
    call.child(ARG_LIST).map(|a| a.children().collect()).unwrap_or_default()
}

/// Whether a node contains a comment, other than before its first token.
pub(crate) fn contains_comment(node: SyntaxNode<'_>) -> bool {
    node.tokens()
        .skip(1)
        .any(|t| t.leading_trivia().any(|p| p.class() != tx0_syntax::TriviaClass::Whitespace))
}

/// The name a call or `new` expression calls: the identifier of a plain name, or the last
/// name of a member access, as `log` in `console.log(x)`.
pub(crate) fn callee_name(call: SyntaxNode<'_>) -> Option<&str> {
    let callee = callee(call)?;
    match callee.kind() {
        k if k == NAME_REF || k == MEMBER_EXPR => {
            callee.last_token().filter(|t| is_name_token(*t)).map(token_str)
        }
        _ => None,
    }
}

/// Whether a token can be a name, as any keyword after `.` can.
pub(crate) fn is_name_token(token: SyntaxToken<'_>) -> bool {
    token.kind() == IDENT || tx0_ts::kind::KEYWORDS.contains(token.kind())
}

/// The object and the member name of a member access `object.name` or `object?.name`, or
/// `None` for other expressions and private names.
pub(crate) fn member(expr: SyntaxNode<'_>) -> Option<(SyntaxNode<'_>, &str)> {
    let expr = unparen(expr);
    if expr.kind() != MEMBER_EXPR {
        return None;
    }
    let name = expr.last_token().filter(|t| is_name_token(*t))?;
    Some((expr.first_child()?, token_str(name)))
}

/// Whether a file is annotated for Flow with `@flow` in a comment before its first line of
/// code. Flow's type arguments, as in `useRef<Node | null>(null)`, read as comparisons
/// when such a file is parsed as JavaScript.
pub(crate) fn flow_file(text: &str) -> bool {
    let code = text.trim_start();
    let header_end = code.find(|c: char| !c.is_whitespace()).map_or(0, |_| {
        let mut end = 0;
        let mut rest = code;
        loop {
            let trimmed = rest.trim_start();
            end += rest.len() - trimmed.len();
            if let Some(after) = trimmed.strip_prefix("/*") {
                let close = after.find("*/").map_or(after.len(), |i| i + 2);
                end += 2 + close;
                rest = &after[close..];
            } else if trimmed.starts_with("//") {
                let line = trimmed.find('\n').map_or(trimmed.len(), |i| i + 1);
                end += line;
                rest = &trimmed[line..];
            } else {
                break end;
            }
        }
    });
    code[..header_end].contains("@flow")
}

/// The name of a type reference that is a single name without type arguments, as
/// `string` or `Date`.
pub(crate) fn simple_type_name(node: SyntaxNode<'_>) -> Option<&str> {
    if node.kind() != tx0_ts::kind::TYPE_REF || node.children().next().is_some() {
        return None;
    }
    let mut tokens = node.child_tokens();
    let (Some(name), None) = (tokens.next(), tokens.next()) else { return None };
    Some(token_str(name))
}

/// The names that `typeof` queries in type positions start with, as `config` in
/// `typeof config.port`. The name resolution does not follow these, so rules that ask
/// whether a name is used look here too.
pub(crate) fn type_query_names<'a>(cx: &tx0_rule::Context<'a>) -> Vec<&'a [u8]> {
    let mut names: Vec<&[u8]> = cx
        .nodes_of(tx0_ts::kind::TYPE_QUERY)
        .filter_map(|q| {
            // The first name after `typeof`, which is a keyword and so a name token itself.
            q.tokens()
                .find(|t| t.kind() != tx0_ts::kind::TYPEOF_KW && (t.kind() == IDENT || is_name_token(*t)))
        })
        .map(tx0_syntax::SyntaxToken::text)
        .collect();
    names.sort_unstable();
    names.dedup();
    names
}

/// The nodes inside a function body, or another node, that run as part of it: its
/// descendants without those of nested functions, which run on their own.
pub(crate) fn own_descendants(node: SyntaxNode<'_>) -> Vec<SyntaxNode<'_>> {
    // Node ids are in preorder and a subtree is the range up to its end: one pass over the
    // range, jumping over the inside of nested functions.
    let tree = node.tree();
    let end = tree.nodes()[node.id().index()].subtree_end;
    let mut out = Vec::new();
    let mut next = node.id().0 + 1;
    while next < end {
        let current = tree.node(tx0_syntax::NodeId(next));
        out.push(current);
        next = if FUNCTIONS.contains(&current.kind()) {
            tree.nodes()[current.id().index()].subtree_end
        } else {
            next + 1
        };
    }
    out
}

/// The node child of the parent that comes right before a node.
pub(crate) fn previous_sibling(node: SyntaxNode<'_>) -> Option<SyntaxNode<'_>> {
    // Ids are in preorder: the node just before this one is the last node of the previous
    // sibling's subtree, or the parent if there is no previous sibling. Climbing from it is
    // as deep as the tree, where walking the siblings is as long as the block.
    let parent = node.parent()?;
    let before = node.id().0.checked_sub(1)?;
    if before == parent.id().0 {
        return None;
    }
    let mut current = node.tree().node(tx0_syntax::NodeId(before));
    while current.parent()? != parent {
        current = current.parent()?;
    }
    Some(current)
}

/// The innermost function around a node, as listed in [`FUNCTIONS`].
pub(crate) fn enclosing_function(node: SyntaxNode<'_>) -> Option<SyntaxNode<'_>> {
    tx0_syntax::shape::nearest(node, &FUNCTIONS)
}

/// Whether the value of an expression is thrown away, because it is a statement of its
/// own, possibly in parentheses.
pub(crate) fn discarded(expr: SyntaxNode<'_>) -> bool {
    let mut node = expr;
    while let Some(parent) = node.parent().filter(|p| p.kind() == PAREN_EXPR) {
        node = parent;
    }
    node.parent().is_some_and(|p| p.kind() == EXPR_STMT)
}

/// The value of a string literal or template without substitutions, if the expression is
/// one.
pub(crate) fn string_constant(expr: SyntaxNode<'_>) -> Option<String> {
    match constant(expr)? {
        Constant::String(s) => Some(s),
        _ => None,
    }
}

/// Whether a call certainly returns a promise, because it calls an async function of this
/// file: a function declaration or a `const` initialized with a function expression or
/// arrow function, declared `async`, or an async method of the enclosing class called on
/// `this`. Async generators return iterators and do not count.
pub(crate) fn calls_local_async(scopes: &Scopes<'_>, call: SyntaxNode<'_>) -> bool {
    if call.kind() != CALL_EXPR || call.child_token(QUESTION_DOT).is_some() {
        return false;
    }
    let Some(callee) = callee(call) else { return false };
    if callee.kind() == NAME_REF {
        let Target::Variable(var) = scopes.resolve(callee) else { return false };
        let mut bindings = scopes.bindings(var);
        let (Some(binding), None) = (bindings.next(), bindings.next()) else { return false };
        let asynchronous = match binding.kind {
            BindingKind::Function => is_async_function(binding.node),
            BindingKind::Const => {
                binding.node.first_child().is_some_and(|n| n.kind() == NAME)
                    && binding.node.children().last().map(unparen).is_some_and(is_async_function)
            }
            _ => false,
        };
        // Checked last: a function called often has many references.
        return asynchronous && !scopes.references(var).any(|r| r.access.writes());
    }
    let Some((object, name)) = member(callee) else { return false };
    if unparen(object).kind() != THIS_EXPR {
        return false;
    }
    let Some(class_body) = this_class_body(callee) else { return false };
    let mut methods =
        class_body.children().filter(|m| member_name_token(*m).is_some_and(|t| token_str(t) == name));
    match (methods.next(), methods.next()) {
        (Some(method), None) => method.kind() == METHOD && is_async_function(method),
        _ => false,
    }
}

/// Whether a function declaration, expression, arrow function or method is `async` and not
/// a generator.
pub(crate) fn is_async_function(node: SyntaxNode<'_>) -> bool {
    [FUNCTION_DECL, FUNCTION_EXPR, ARROW_FUNCTION, METHOD].contains(&node.kind())
        && node.child_token(ASYNC_KW).is_some()
        && node.child_token(STAR).is_none()
}

/// The body of the class whose instance `this` is at a node: the class around the nearest
/// enclosing function that has its own `this`, if that function is a method, accessor,
/// constructor, field initializer or static block of a class.
pub(crate) fn this_class_body(node: SyntaxNode<'_>) -> Option<SyntaxNode<'_>> {
    let function = node.ancestors().find(|a| FUNCTIONS.contains(&a.kind()) && a.kind() != ARROW_FUNCTION)?;
    let body = function.parent()?;
    (body.kind() == CLASS_BODY && function.kind() != FUNCTION_DECL && function.kind() != FUNCTION_EXPR)
        .then_some(body)
}

#[cfg(test)]
mod tests {
    use super::{number_value, string_value};

    #[test]
    fn string_values() {
        let cases: [(&str, Option<&str>); 20] = [
            ("'plain'", Some("plain")),
            ("''", Some("")),
            ("'", None),
            (r#""a\tb\n\\\"""#, Some("a\tb\n\\\"")),
            (r"'\r\b\f\v'", Some("\r\u{8}\u{c}\u{b}")),
            (r"'\x41B\u{1F600}'", Some("AB\u{1F600}")),
            (r"'A'", Some("A")),
            (r"'\u004'", None),
            (r"'\xZ1'", None),
            (r"'\'", None),
            ("'line \\\ncontinued'", Some("line continued")),
            ("'line \\\r\ncontinued'", Some("line continued")),
            ("'line \\\rcontinued'", Some("line continued")),
            ("'line \\\u{2028}continued'", Some("line continued")),
            (r"'\a\q'", Some("aq")),
            (r"'\0'", Some("\0")),
            (r"'\07'", None),
            (r"'\8'", None),
            (r"'\ud800'", None),
            ("`tpl`", Some("tpl")),
        ];
        for (literal, value) in cases {
            assert_eq!(string_value(literal.as_bytes()).as_deref(), value, "{literal}");
        }
    }

    #[test]
    fn number_values() {
        let cases: [(&str, f64); 9] = [
            ("0", 0.0),
            ("1_000", 1000.0),
            (".5", 0.5),
            ("5.", 5.0),
            ("1e3", 1000.0),
            ("0x1F", 31.0),
            ("0o17", 15.0),
            ("0b101", 5.0),
            ("017", 15.0),
        ];
        for (literal, value) in cases {
            assert_eq!(number_value(literal.as_bytes()), Some(value), "{literal}");
        }
    }
}
