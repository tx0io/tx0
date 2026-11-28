//! Questions about Java syntax that several rules ask.

use tx0_java::kind::{
    ARG_LIST, ARRAY_INIT, ASSERT_STMT, ASSIGN_EXPR, BANG, BINARY_EXPR, BLOCK, BREAK_STMT, CATCH_CLAUSE,
    CLASS_BODY, CONTINUE_STMT, DO_STMT, EMPTY_STMT, ENUM_BODY, EXPR_STMT, FOR_STMT, FOREACH_STMT, IF_STMT,
    LABELED_STMT, LAMBDA_EXPR, LITERAL, LOCAL_VAR_DECL, METHOD_CALL, MINUS2, NAME_REF, NAME_TOKENS,
    NEW_ARRAY_EXPR, NEW_EXPR, PAREN_EXPR, PLUS2, POSTFIX_EXPR, PREFIX_EXPR, RETURN_STMT, SEMICOLON,
    SOURCE_FILE, SUPER_KW, SWITCH_EXPR, SWITCH_GROUP, SWITCH_STMT, THIS_EXPR, THIS_KW, THROW_STMT, TRUE_KW,
    TRY_STMT, TYPE_ARGS, WHILE_STMT, YIELD_STMT,
};
use tx0_rule::Context;
use tx0_syntax::{Element, SyntaxKind, SyntaxNode, SyntaxToken};

/// Statements that repeat their body.
pub(crate) const LOOPS: [SyntaxKind; 4] = [FOR_STMT, FOREACH_STMT, WHILE_STMT, DO_STMT];

/// Whether two nodes consist of the same tokens, ignoring whitespace and comments.
pub(crate) fn same_tokens(a: SyntaxNode<'_>, b: SyntaxNode<'_>) -> bool {
    fn significant(n: SyntaxNode<'_>) -> impl Iterator<Item = (SyntaxKind, &[u8])> {
        n.tokens().filter(|t| !t.text().is_empty()).map(|t| (t.kind(), t.text()))
    }
    significant(a).eq(significant(b))
}

/// Whether evaluating the expression twice may give two different values or have effects:
/// it calls a method, creates an object or array, assigns, increments or decrements
/// something, or contains a lambda or a switch expression.
pub(crate) fn may_vary(expr: SyntaxNode<'_>) -> bool {
    expr.descendants().any(|n| {
        let kind = n.kind();
        [METHOD_CALL, NEW_EXPR, NEW_ARRAY_EXPR, ARRAY_INIT, ASSIGN_EXPR, LAMBDA_EXPR, SWITCH_EXPR]
            .contains(&kind)
            || ((kind == PREFIX_EXPR || kind == POSTFIX_EXPR)
                && n.child_tokens().any(|t| t.kind() == PLUS2 || t.kind() == MINUS2))
    })
}

/// Whether the expression reads a name or `this`, as opposed to being made of constants
/// only.
pub(crate) fn has_name(expr: SyntaxNode<'_>) -> bool {
    expr.descendants().any(|n| n.kind() == NAME_REF || n.kind() == THIS_EXPR)
}

/// The node without enclosing parentheses.
pub(crate) fn unparen(mut node: SyntaxNode<'_>) -> SyntaxNode<'_> {
    while node.kind() == PAREN_EXPR {
        match node.first_child() {
            Some(inner) => node = inner,
            None => break,
        }
    }
    node
}

/// The source text of a node on one line, for messages.
pub(crate) fn one_line(cx: &Context<'_>, node: SyntaxNode<'_>) -> String {
    cx.text_of(node).split_whitespace().collect::<Vec<_>>().join(" ")
}

/// A binary expression or an assignment, taken apart. The operator can be several adjacent
/// tokens, as `>` `>` `=` for `>>=`, and is given as its text.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Operation<'a> {
    pub(crate) left: SyntaxNode<'a>,
    pub(crate) operator: &'a str,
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
    let range = first.text_range().start as usize..last.text_range().end as usize;
    let operator = std::str::from_utf8(expr.tree().text().get(range)?).ok()?;
    Some(Operation { left, operator, right })
}

/// A method call, taken apart.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Call<'a> {
    /// The expression before the dot, if any.
    pub(crate) receiver: Option<SyntaxNode<'a>>,
    /// The method's name, or `this` or `super` for a call of a constructor.
    pub(crate) name: SyntaxToken<'a>,
    pub(crate) args: SyntaxNode<'a>,
}

impl<'a> Call<'a> {
    /// The parts of a `METHOD_CALL`.
    pub(crate) fn of(call: SyntaxNode<'a>) -> Option<Self> {
        if call.kind() != METHOD_CALL {
            return None;
        }
        let args = call.child(ARG_LIST)?;
        let receiver = call.first_child().filter(|c| c.kind() != ARG_LIST && c.kind() != TYPE_ARGS);
        let name = call
            .child_tokens()
            .filter(|t| NAME_TOKENS.contains(t.kind()) || t.kind() == THIS_KW || t.kind() == SUPER_KW)
            .last()?;
        Some(Self { receiver, name, args })
    }

    pub(crate) fn named(&self, name: &str) -> bool {
        self.name.text() == name.as_bytes()
    }

    /// The arguments.
    pub(crate) fn arguments(&self) -> impl Iterator<Item = SyntaxNode<'a>> + 'a {
        self.args.children()
    }

    pub(crate) fn arg_count(&self) -> usize {
        self.args.children().count()
    }
}

/// Whether a node is part of a statement the parser had to recover around: one that
/// contains a syntax error or comes right after one.
pub(crate) fn recovered(node: SyntaxNode<'_>) -> bool {
    let lists = [BLOCK, SOURCE_FILE, CLASS_BODY, ENUM_BODY, SWITCH_GROUP];
    let statement = std::iter::once(node)
        .chain(node.ancestors())
        .find(|n| n.parent().is_some_and(|p| lists.contains(&p.kind())));
    let Some(statement) = statement else { return false };
    if statement.descendants().any(|d| d.kind() == SyntaxKind::ERROR) {
        return true;
    }
    let parent = statement.parent().expect("a statement has a parent");
    parent.children().take_while(|c| *c != statement).last().is_some_and(|c| c.kind() == SyntaxKind::ERROR)
}

/// Whether an expression is among the arguments of a method whose name starts with
/// `assert`, `expect` or `verify`, as in tests that check an operator itself.
pub(crate) fn asserted(expr: SyntaxNode<'_>) -> bool {
    expr.ancestors()
        .take_while(|a| a.kind() != LAMBDA_EXPR && a.kind() != CLASS_BODY)
        .filter_map(Call::of)
        .any(|call| {
            let name = call.name.text();
            name.starts_with(b"assert") || name.starts_with(b"expect") || name.starts_with(b"verify")
        })
}

/// Whether a statement, if reached, may complete normally: `Some(false)` when it certainly
/// cannot, as a `return` or a block that ends in one; `Some(true)` when it certainly can;
/// `None` when that depends on more than is worked out here, as for `switch` and `try`.
pub(crate) fn completes(stmt: SyntaxNode<'_>) -> Option<bool> {
    let kind = stmt.kind();
    if [RETURN_STMT, THROW_STMT, BREAK_STMT, CONTINUE_STMT, YIELD_STMT].contains(&kind) {
        return Some(false);
    }
    if kind == BLOCK {
        let mut all = Some(true);
        for child in stmt.children() {
            match completes(child) {
                Some(false) => return Some(false),
                Some(true) => {}
                None => all = None,
            }
        }
        return all;
    }
    if kind == IF_STMT {
        let mut branches = stmt.children().skip(1);
        let then = branches.next()?;
        let Some(otherwise) = branches.next() else { return Some(true) };
        return match (completes(then), completes(otherwise)) {
            (Some(true), _) | (_, Some(true)) => Some(true),
            (Some(false), Some(false)) => Some(false),
            _ => None,
        };
    }
    if kind == WHILE_STMT || kind == FOR_STMT || kind == DO_STMT {
        let forever = loop_forever(stmt);
        return Some(!forever || breaks_out(stmt));
    }
    if kind == FOREACH_STMT
        || kind == EXPR_STMT
        || kind == LOCAL_VAR_DECL
        || kind == EMPTY_STMT
        || kind == ASSERT_STMT
    {
        return Some(true);
    }
    None
}

/// Whether a loop's condition is the literal `true` or missing, as in `for (;;)`.
fn loop_forever(stmt: SyntaxNode<'_>) -> bool {
    let condition = if stmt.kind() == FOR_STMT {
        let mut after_first_semicolon = false;
        let mut found = None;
        for element in stmt.elements() {
            match element {
                Element::Token(t) if t.kind() == SEMICOLON => {
                    if after_first_semicolon {
                        break;
                    }
                    after_first_semicolon = true;
                }
                Element::Node(n) if after_first_semicolon => {
                    found = Some(n);
                    break;
                }
                _ => {}
            }
        }
        match found {
            None => return true,
            Some(n) => n,
        }
    } else if stmt.kind() == DO_STMT {
        match stmt.children().nth(1) {
            Some(c) => c,
            None => return false,
        }
    } else {
        match stmt.first_child() {
            Some(c) => c,
            None => return false,
        }
    };
    let condition = unparen(condition);
    condition.kind() == LITERAL && condition.first_token().is_some_and(|t| t.kind() == TRUE_KW)
}

/// Whether a loop or `switch` contains a `break` that leaves it: one without a label that
/// is not inside a nested loop or `switch`, or one with the label of the statement.
pub(crate) fn breaks_out(stmt: SyntaxNode<'_>) -> bool {
    let label = stmt.parent().filter(|p| p.kind() == LABELED_STMT).and_then(SyntaxNode::first_token);
    stmt.descendants().filter(|n| n.kind() == BREAK_STMT).any(|brk| {
        if let Some(target) = brk.child_tokens().find(|t| NAME_TOKENS.contains(t.kind())) {
            return label.is_some_and(|l| l.text() == target.text());
        }
        let owner = brk.ancestors().find(|a| {
            LOOPS.contains(&a.kind()) || a.kind() == SWITCH_STMT || a.kind() == SWITCH_EXPR || is_body(*a)
        });
        owner == Some(stmt)
    })
}

/// Whether a node is the body of something that runs apart from the code around it: a
/// lambda or a class body.
pub(crate) fn is_body(node: SyntaxNode<'_>) -> bool {
    [LAMBDA_EXPR, CLASS_BODY, ENUM_BODY].contains(&node.kind())
}

/// Whether a node is inside the block of a `try` statement that catches something, where a
/// call can be meant to throw.
pub(crate) fn in_try_with_catch(node: SyntaxNode<'_>) -> bool {
    let mut child = node;
    for ancestor in node.ancestors() {
        if is_body(ancestor) {
            return false;
        }
        if ancestor.kind() == TRY_STMT
            && child.kind() == BLOCK
            && ancestor.child(BLOCK) == Some(child)
            && ancestor.child(CATCH_CLAUSE).is_some()
        {
            return true;
        }
        child = ancestor;
    }
    false
}

/// Whether a `!` token is among the direct tokens of a node.
pub(crate) fn negates(node: SyntaxNode<'_>) -> bool {
    node.kind() == PREFIX_EXPR && node.child_token(BANG).is_some()
}

/// The value of an integer literal as Java reads it, with its type: `(value, true)` for a
/// `long` literal. Hexadecimal, octal and binary literals of type `int` can stand for
/// negative values, as `0xFFFFFFFF` for -1. `None` for a decimal literal out of range,
/// which Java accepts only after a minus sign.
pub(crate) fn int_literal(text: &[u8]) -> Option<(i64, bool)> {
    let text: String = String::from_utf8_lossy(text).chars().filter(|&c| c != '_').collect();
    let long = text.ends_with(['l', 'L']);
    let digits = text.trim_end_matches(['l', 'L']);
    let lower = digits.to_ascii_lowercase();
    let (digits, radix) = if let Some(hex) = lower.strip_prefix("0x") {
        (hex.to_owned(), 16)
    } else if let Some(binary) = lower.strip_prefix("0b") {
        (binary.to_owned(), 2)
    } else if lower.len() > 1 && lower.starts_with('0') {
        (lower[1..].to_owned(), 8)
    } else {
        (lower, 10)
    };
    let value = u64::from_str_radix(&digits, radix).ok()?;
    match (long, radix) {
        (true, 10) => i64::try_from(value).ok().map(|v| (v, true)),
        // The bits of the literal, read as a two's complement number.
        (true, _) => Some((i64::from_ne_bytes(value.to_ne_bytes()), true)),
        (false, 10) => i32::try_from(value).ok().map(|v| (i64::from(v), false)),
        (false, _) => {
            let bits = u32::try_from(value).ok()?;
            Some((i64::from(i32::from_ne_bytes(bits.to_ne_bytes())), false))
        }
    }
}

/// The ancestors of a node up to the body of the method, constructor, initializer or
/// lambda it is in.
pub(crate) fn enclosing(node: SyntaxNode<'_>) -> impl Iterator<Item = SyntaxNode<'_>> {
    node.ancestors().take_while(|a| !is_body(*a))
}

/// Whether a node runs while a monitor is held: inside a `synchronized` block or a
/// `synchronized` method, within the same body.
pub(crate) fn holds_monitor(node: SyntaxNode<'_>) -> bool {
    enclosing(node).any(|a| {
        a.kind() == tx0_java::kind::SYNCHRONIZED_STMT
            || (a.kind() == tx0_java::kind::METHOD_DECL
                && crate::decl::has_modifier(a, tx0_java::kind::SYNCHRONIZED_KW))
    })
}

/// Whether a node is inside a loop within the same body.
pub(crate) fn in_loop(node: SyntaxNode<'_>) -> bool {
    enclosing(node).any(|a| LOOPS.contains(&a.kind()))
}

/// A hash of a word, FNV-1a, for indexes that only need to tell words apart quickly.
pub(crate) fn word_hash(word: &[u8]) -> u64 {
    word.iter().fold(0xcbf2_9ce4_8422_2325, |h, b| (h ^ u64::from(*b)).wrapping_mul(0x0100_0000_01b3))
}

/// The method calls of a file by the name of the method, built once per file, so that a
/// rule that looks for a few method names pays only for calls of those names. Each entry
/// is the hash of the name, the call and the name token, sorted.
struct CallNames(Vec<(u64, tx0_syntax::NodeId, tx0_syntax::TokenId)>);

/// The calls of methods with one of the given names, in text order, taken apart.
pub(crate) fn calls_named<'a>(cx: &Context<'a>, names: &[&str]) -> Vec<(SyntaxNode<'a>, Call<'a>)> {
    let tree = cx.tree();
    let index = cx.shared(|_| {
        let mut calls: Vec<(u64, tx0_syntax::NodeId, tx0_syntax::TokenId)> = cx
            .nodes_of(METHOD_CALL)
            .filter_map(|n| Call::of(n).map(|c| (word_hash(c.name.text()), n.id(), c.name.id())))
            .collect();
        calls.sort_unstable();
        CallNames(calls)
    });
    let mut found: Vec<(SyntaxNode<'a>, Call<'a>)> = Vec::new();
    for name in names {
        let name = name.as_bytes();
        let hash = word_hash(name);
        let start = index.0.partition_point(|(h, ..)| *h < hash);
        for (h, id, t) in &index.0[start..] {
            if *h != hash {
                break;
            }
            if tree.token(*t).text() != name {
                continue;
            }
            let node = tree.node(*id);
            if let Some(call) = Call::of(node) {
                found.push((node, call));
            }
        }
    }
    if names.len() > 1 {
        found.sort_by_key(|(n, _)| n.text_range().start);
    }
    found
}

/// The nodes of several kinds, in text order with parents before their children, as a walk
/// of the whole tree would meet them, from the kind index.
pub(crate) fn nodes_of_kinds<'a>(cx: &Context<'a>, kinds: &[SyntaxKind]) -> Vec<SyntaxNode<'a>> {
    let mut nodes: Vec<SyntaxNode<'a>> = kinds.iter().flat_map(|&k| cx.nodes_of(k)).collect();
    if kinds.len() > 1 {
        nodes.sort_unstable_by_key(|n| n.id().0);
    }
    nodes
}
