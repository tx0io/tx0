//! Questions about PHP syntax that several rules ask.

use tx0_php::kind::*;
use tx0_rule::Context;
use tx0_syntax::{SyntaxKind, SyntaxNode, SyntaxToken, shape};

pub(crate) use tx0_syntax::shape::snippet;

/// An expression without the parentheses around it.
pub(crate) fn unparen(node: SyntaxNode<'_>) -> SyntaxNode<'_> {
    shape::innermost(node, PAREN_EXPR)
}

/// Kinds of the nodes that start a new scope of variables.
pub(crate) const FUNCTIONS: [SyntaxKind; 4] = [FUNCTION_DECL, METHOD_DECL, CLOSURE, ARROW_FN];

/// Kinds of class-like declarations.
pub(crate) const CLASSES: [SyntaxKind; 5] = [CLASS_DECL, INTERFACE_DECL, TRAIT_DECL, ENUM_DECL, ANON_CLASS];

/// Whether two nodes have the same tokens, keywords compared whatever their case, as PHP
/// reads them.
pub(crate) fn same_tokens_any_case(first: SyntaxNode<'_>, second: SyntaxNode<'_>) -> bool {
    let (mut left, mut right) = (first.tokens(), second.tokens());
    loop {
        match (left.next(), right.next()) {
            (None, None) => return true,
            (Some(one), Some(other)) if one.kind() == other.kind() && same_text(one, other) => {}
            _ => return false,
        }
    }
}

/// A hash of the tokens of a node that is the same for nodes that [`same_tokens_any_case`]
/// finds the same: keywords count by their kind only.
pub(crate) fn tokens_hash_any_case(node: SyntaxNode<'_>) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut hasher = std::hash::DefaultHasher::new();
    for token in node.tokens() {
        token.kind().hash(&mut hasher);
        if !KEYWORDS.contains(token.kind()) {
            token.text().hash(&mut hasher);
        }
    }
    hasher.finish()
}

/// Keywords and names of functions and classes are compared without regard to case, as
/// PHP compares them; everything else exactly.
fn same_text(a: SyntaxToken<'_>, b: SyntaxToken<'_>) -> bool {
    if KEYWORDS.contains(a.kind()) {
        return true;
    }
    a.text() == b.text()
}

/// Whether evaluating an expression twice could give different values or have effects:
/// it calls something, creates an object, assigns, increments or includes.
pub(crate) fn may_vary(expr: SyntaxNode<'_>) -> bool {
    expr.descendants().any(|n| {
        matches!(
            n.kind(),
            CALL_EXPR
                | METHOD_CALL
                | STATIC_CALL
                | NEW_EXPR
                | ASSIGN_EXPR
                | PREFIX_EXPR
                | POSTFIX_EXPR
                | INCLUDE_EXPR
                | YIELD_EXPR
                | YIELD_FROM_EXPR
                | SHELL_EXEC
                | EXIT_EXPR
                | EVAL_EXPR
                | CLOSURE
                | ARROW_FN
                | PRINT_EXPR
                | THROW_EXPR
        ) && (n.kind() != PREFIX_EXPR || n.first_token().is_some_and(|t| matches!(t.kind(), PLUS2 | MINUS2)))
    })
}

/// Whether a node or one inside it is an ERROR node: the parser recovered there, and the
/// tree may not be what was meant.
pub(crate) fn recovered(node: SyntaxNode<'_>) -> bool {
    node.has_error()
}

/// The operator token of a binary or assignment expression and its operands.
pub(crate) struct Operation<'a> {
    pub(crate) left: SyntaxNode<'a>,
    pub(crate) op: SyntaxToken<'a>,
    pub(crate) right: SyntaxNode<'a>,
}

pub(crate) fn operation(expr: SyntaxNode<'_>) -> Option<Operation<'_>> {
    if !matches!(expr.kind(), BINARY_EXPR | ASSIGN_EXPR) {
        return None;
    }
    let mut children = expr.children();
    let left = children.next()?;
    let right = children.next()?;
    let op = expr.child_tokens().next()?;
    Some(Operation { left, op, right })
}

/// A call of a function by its name, as `strpos($a, $b)` or `\strpos($a, $b)`.
pub(crate) struct Call<'a> {
    pub(crate) node: SyntaxNode<'a>,
    name: std::borrow::Cow<'a, str>,
    args: Option<SyntaxNode<'a>>,
}

impl<'a> Call<'a> {
    /// The call, if it calls a function by a plain name. The name is lowercase, without a
    /// leading backslash; a name with a namespace is not a call of a global function and
    /// gives `None`.
    pub(crate) fn of(node: SyntaxNode<'a>) -> Option<Self> {
        if node.kind() != CALL_EXPR {
            return None;
        }
        let callee = node.first_child()?;
        if callee.kind() != NAME_EXPR {
            return None;
        }
        let text = std::str::from_utf8(callee.text()).ok()?;
        let text = text.strip_prefix('\\').unwrap_or(text);
        if text.contains('\\') {
            return None;
        }
        Some(Self {
            node,
            name: if text.bytes().any(|b| b.is_ascii_uppercase()) {
                text.to_ascii_lowercase().into()
            } else {
                text.into()
            },
            args: node.child(ARG_LIST),
        })
    }

    pub(crate) fn name(&self) -> &str {
        &self.name
    }

    /// The arguments, in order: expressions, named and spread arguments.
    pub(crate) fn args(&self) -> impl Iterator<Item = SyntaxNode<'a>> + 'a {
        self.args.into_iter().flat_map(SyntaxNode::children)
    }

    pub(crate) fn arg_count(&self) -> usize {
        self.args().count()
    }

    /// The positional argument at `index`, if every argument before it is positional too.
    pub(crate) fn arg(&self, index: usize) -> Option<SyntaxNode<'a>> {
        for (i, arg) in self.args().enumerate() {
            if matches!(arg.kind(), NAMED_ARG | SPREAD_ARG) {
                return None;
            }
            if i == index {
                return Some(arg);
            }
        }
        None
    }

    /// Whether some argument is spread or named, so that positions say little.
    pub(crate) fn has_unusual_args(&self) -> bool {
        self.args().any(|a| matches!(a.kind(), NAMED_ARG | SPREAD_ARG))
            || self.args.is_some_and(|a| a.child_token(DOT3).is_some())
    }
}

/// The calls of global functions in the file, with their lowercase names.
pub(crate) fn calls<'a>(cx: &Context<'a>) -> impl Iterator<Item = Call<'a>> + 'a {
    cx.nodes_of(CALL_EXPR).filter_map(Call::of)
}

/// The name of a method call, `$x->name(...)` or `X::name(...)`, lowercase.
pub(crate) fn method_name(call: SyntaxNode<'_>) -> Option<String> {
    if !matches!(call.kind(), METHOD_CALL | STATIC_CALL) {
        return None;
    }
    let token = call
        .child_tokens()
        .filter(|t| t.kind() != ARROW && t.kind() != NULLSAFE_ARROW && t.kind() != COLON2)
        .last()?;
    if !NAME_LIKE.contains(token.kind()) {
        return None;
    }
    Some(String::from_utf8_lossy(token.text()).to_ascii_lowercase())
}

/// The value of a string literal without interpolation. Escapes are decoded as far as
/// the rules need: backslashes before quotes and backslashes, and in double-quoted strings
/// the common letters.
pub(crate) fn string_value(node: SyntaxNode<'_>) -> Option<String> {
    let node = unparen(node);
    if node.kind() != LITERAL {
        return None;
    }
    let token = node.first_token()?;
    if token.kind() != STRING {
        return None;
    }
    let text = std::str::from_utf8(token.text()).ok()?;
    let (double, body) = if let Some(body) = text.strip_prefix('\'') {
        (false, body.strip_suffix('\'')?)
    } else {
        (true, text.strip_prefix('"')?.strip_suffix('"')?)
    };
    let mut out = String::with_capacity(body.len());
    let mut chars = body.chars();
    while let Some(c) = chars.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        match chars.next() {
            Some('\'') if !double => out.push('\''),
            Some('"') if double => out.push('"'),
            Some('$') if double => out.push('$'),
            Some('n') if double => out.push('\n'),
            Some('t') if double => out.push('\t'),
            Some('r') if double => out.push('\r'),
            Some('\\') | None => out.push('\\'),
            Some(other) => {
                out.push('\\');
                out.push(other);
            }
        }
    }
    Some(out)
}

/// Whether a node is the literal `true`, `false` or `null`, in any case.
pub(crate) fn literal_keyword(node: SyntaxNode<'_>) -> Option<SyntaxKind> {
    let node = unparen(node);
    if node.kind() != LITERAL {
        return None;
    }
    let kind = node.first_token()?.kind();
    matches!(kind, TRUE_KW | FALSE_KW | NULL_KW).then_some(kind)
}

/// The value of an integer literal, with a sign before it.
pub(crate) fn int_value(node: SyntaxNode<'_>) -> Option<i64> {
    let node = unparen(node);
    if node.kind() == PREFIX_EXPR && node.first_token()?.kind() == MINUS {
        return int_value(node.first_child()?).map(|v| -v);
    }
    if node.kind() != LITERAL {
        return None;
    }
    let token = node.first_token()?;
    if token.kind() != INT {
        return None;
    }
    let raw = token.text();
    // Most literals have no separators; only those with one are copied.
    let owned: String;
    let text = if raw.contains(&b'_') {
        owned = String::from_utf8_lossy(raw).chars().filter(|&c| c != '_').collect();
        owned.as_str()
    } else {
        std::str::from_utf8(raw).ok()?
    };
    match text.as_bytes() {
        [b'0', b'x' | b'X', ..] => i64::from_str_radix(&text[2..], 16).ok(),
        [b'0', b'b' | b'B', ..] => i64::from_str_radix(&text[2..], 2).ok(),
        [b'0', b'o' | b'O', ..] => i64::from_str_radix(&text[2..], 8).ok(),
        _ if text.len() > 1 && text.starts_with('0') => i64::from_str_radix(&text[1..], 8).ok(),
        _ => text.parse().ok(),
    }
}

/// The name of a simple variable, `$x`, without the dollar sign.
pub(crate) fn variable_name(node: SyntaxNode<'_>) -> Option<&str> {
    let node = unparen(node);
    if node.kind() != VARIABLE {
        return None;
    }
    std::str::from_utf8(node.first_token()?.text()).ok()?.strip_prefix('$')
}

/// The name of a constant or class written as a plain name, lowercase, without a leading
/// backslash.
pub(crate) fn plain_name(node: SyntaxNode<'_>) -> Option<String> {
    let node = unparen(node);
    if node.kind() != NAME_EXPR {
        return None;
    }
    let text = String::from_utf8_lossy(node.text()).into_owned();
    Some(text.strip_prefix('\\').unwrap_or(&text).to_ascii_lowercase())
}

/// The function, method, closure or arrow function a node is in.
pub(crate) fn enclosing_function(node: SyntaxNode<'_>) -> Option<SyntaxNode<'_>> {
    shape::nearest(node, &FUNCTIONS)
}

/// The function or method a node is in, past closures and arrow functions, unless a class
/// declared in between comes first.
pub(crate) fn enclosing_declaration(node: SyntaxNode<'_>) -> Option<SyntaxNode<'_>> {
    node.ancestors()
        .find(|a| matches!(a.kind(), FUNCTION_DECL | METHOD_DECL) || CLASSES.contains(&a.kind()))
        .filter(|a| matches!(a.kind(), FUNCTION_DECL | METHOD_DECL))
}

/// The span of the first token of a node, such as the keyword of a statement: a place to
/// report that does not change when the statement's body does.
pub(crate) fn keyword_span(node: SyntaxNode<'_>) -> tx0_diagnostics::Span {
    let range = node.first_token().map_or(node.text_range(), tx0_syntax::SyntaxToken::text_range);
    tx0_diagnostics::Span::new(range.start, range.end)
}

/// Whether a declaration has a modifier, such as `static` or `abstract`.
pub(crate) fn has_modifier(decl: SyntaxNode<'_>, modifier: SyntaxKind) -> bool {
    decl.child(MODIFIERS).is_some_and(|m| m.child_tokens().any(|t| t.kind() == modifier))
}

/// The name declared by a declaration, as written.
pub(crate) fn declared_name(decl: SyntaxNode<'_>) -> Option<SyntaxNode<'_>> {
    decl.child(NAME)
}

/// Whether a statement ends the flow through it: `return`, `throw`, `exit`, `break`,
/// `continue` or `goto`.
pub(crate) fn jumps(stmt: SyntaxNode<'_>) -> bool {
    match stmt.kind() {
        RETURN_STMT | BREAK_STMT | CONTINUE_STMT | GOTO_STMT => true,
        EXPR_STMT => stmt.first_child().is_some_and(|e| matches!(e.kind(), THROW_EXPR | EXIT_EXPR)),
        _ => false,
    }
}

/// Whether a comment is in the text of a node, between its tokens.
pub(crate) fn has_comment(node: SyntaxNode<'_>) -> bool {
    node.tokens().skip(1).any(|t| t.leading_trivia().any(|p| p.kind() != WHITESPACE))
}

/// The bodies of an `if` statement and its `elseif` and `else` clauses, in order, and
/// whether it ends with `else`.
pub(crate) fn if_branches(stmt: SyntaxNode<'_>) -> (Vec<SyntaxNode<'_>>, bool) {
    let mut bodies = Vec::new();
    let mut has_else = false;
    for child in stmt.children() {
        match child.kind() {
            ELSEIF_CLAUSE => bodies.extend(child.children().nth(1)),
            ELSE_CLAUSE => {
                has_else = true;
                bodies.extend(child.first_child());
            }
            _ => {}
        }
    }
    if let Some(first) = stmt.children().nth(1).filter(|c| !matches!(c.kind(), ELSEIF_CLAUSE | ELSE_CLAUSE)) {
        bodies.insert(0, first);
    }
    (bodies, has_else)
}

/// The condition of an `if`, `elseif`, `while` or `do`: the expression between the
/// parentheses.
pub(crate) fn condition(stmt: SyntaxNode<'_>) -> Option<SyntaxNode<'_>> {
    match stmt.kind() {
        IF_STMT | ELSEIF_CLAUSE | WHILE_STMT | SWITCH_STMT => stmt.first_child(),
        DO_STMT => stmt.children().nth(1),
        _ => None,
    }
}

/// Whether a variable is a superglobal.
pub(crate) fn is_superglobal(name: &str) -> bool {
    matches!(
        name,
        "GLOBALS" | "_SERVER" | "_GET" | "_POST" | "_FILES" | "_COOKIE" | "_SESSION" | "_REQUEST" | "_ENV"
    )
}

/// Whether a name looks like that of a password, secret or token.
pub(crate) fn secret_name(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    ["passw", "passwd", "pwd", "secret", "token", "apikey", "api_key", "private_key", "salt", "nonce", "csrf"]
        .iter()
        .any(|word| lower.contains(word))
}

/// The names of the functions a file declares or asks `function_exists` or `is_callable`
/// about, lowercase: functions the file provides a replacement for.
pub(crate) fn provided_functions(cx: &Context<'_>) -> Vec<String> {
    let mut names: Vec<String> = cx
        .nodes_of(FUNCTION_DECL)
        .filter_map(|f| f.child(NAME))
        .map(|n| String::from_utf8_lossy(n.text()).to_ascii_lowercase())
        .collect();
    names.extend(
        calls(cx)
            .filter(|c| c.name() == "function_exists" || c.name() == "is_callable")
            .filter_map(|c| c.arg(0).and_then(string_value))
            .map(|s| s.trim_start_matches('\\').to_ascii_lowercase()),
    );
    names
}

/// The method calls of a file, `$x->name(...)`, `$x?->name(...)` and `X::name(...)`, with
/// their lowercase names.
pub(crate) fn method_calls<'a>(cx: &Context<'a>) -> impl Iterator<Item = (SyntaxNode<'a>, Name<'a>)> + 'a {
    cx.nodes_of(METHOD_CALL).chain(cx.nodes_of(STATIC_CALL)).filter_map(|c| Some((c, lower_method_name(c)?)))
}

/// A lowercase name that borrows the source text when it is lowercase already, so that
/// rules looking at every call allocate nothing for most of them.
#[derive(Clone, PartialEq, Eq)]
pub(crate) struct Name<'a>(std::borrow::Cow<'a, str>);

impl Name<'_> {
    pub(crate) fn as_str(&self) -> &str {
        &self.0
    }
}

impl PartialEq<&str> for Name<'_> {
    fn eq(&self, other: &&str) -> bool {
        self.0 == *other
    }
}

impl PartialEq<str> for Name<'_> {
    fn eq(&self, other: &str) -> bool {
        self.0 == other
    }
}

impl std::fmt::Display for Name<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

/// The lowercase name of a method call, like [`method_name`], without allocating when the
/// name is written in lowercase.
pub(crate) fn lower_method_name(call: SyntaxNode<'_>) -> Option<Name<'_>> {
    let token = call
        .child_tokens()
        .filter(|t| t.kind() != ARROW && t.kind() != NULLSAFE_ARROW && t.kind() != COLON2)
        .last()?;
    if !NAME_LIKE.contains(token.kind()) {
        return None;
    }
    let text = std::str::from_utf8(token.text()).ok()?;
    Some(Name(if text.bytes().any(|b| b.is_ascii_uppercase()) {
        text.to_ascii_lowercase().into()
    } else {
        text.into()
    }))
}

/// The arguments of a call of any kind, in order.
pub(crate) fn call_args(call: SyntaxNode<'_>) -> impl Iterator<Item = SyntaxNode<'_>> {
    call.child(ARG_LIST).into_iter().flat_map(tx0_syntax::SyntaxNode::children)
}

/// The text of a token or node as a string, lossily.
pub(crate) fn text(node: SyntaxNode<'_>) -> String {
    String::from_utf8_lossy(node.text()).into_owned()
}

/// The span of the first token of `kind` among the tokens directly in `node`, such as the
/// operator of a binary expression: a place to report that stays small however long the
/// operands are.
pub(crate) fn token_span(node: SyntaxNode<'_>, kind: SyntaxKind) -> Option<tx0_diagnostics::Span> {
    let range = node.child_tokens().find(|t| t.kind() == kind)?.text_range();
    Some(tx0_diagnostics::Span::new(range.start, range.end))
}

/// The symbols of nodes, as [`crate::symbol`] names them, remembered for every node on the
/// way up, so that naming many nodes of one deep expression takes linear time.
#[derive(Default)]
pub(crate) struct Symbols(std::collections::BTreeMap<tx0_syntax::NodeId, String>);

impl Symbols {
    pub(crate) fn of(&mut self, node: SyntaxNode<'_>) -> String {
        let mut path = Vec::new();
        let mut base = String::new();
        let mut current = Some(node);
        while let Some(n) = current {
            if let Some(known) = self.0.get(&n.id()) {
                base.clone_from(known);
                break;
            }
            path.push(n);
            current = n.parent();
        }
        for n in path.into_iter().rev() {
            if let Some(name) = crate::declared_name(n) {
                base = if base.is_empty() { name } else { format!("{base}.{name}") };
            }
            self.0.insert(n.id(), base.clone());
        }
        base
    }
}

/// Whether a variable is bound here other than by a plain assignment to it: as the key or
/// value of `foreach`, inside the target of a destructuring assignment, after `&`, or in
/// `global`, `static` or a closure's `use`.
fn rebound(variable: SyntaxNode<'_>) -> bool {
    // `&$x` outside a bitwise `$a & $x`.
    let after_amp = variable.first_token().and_then(SyntaxToken::prev_token).is_some_and(|t| t.kind() == AMP)
        && variable.parent().is_none_or(|p| p.kind() != BINARY_EXPR);
    if after_amp {
        return true;
    }
    let mut node = variable;
    while let Some(parent) = node.parent() {
        match parent.kind() {
            k if k == FOREACH_STMT => return parent.first_child() != Some(node),
            k if k == GLOBAL_STMT || k == STATIC_VAR || k == CLOSURE_USE => return true,
            k if k == ASSIGN_EXPR => {
                return parent.first_child() == Some(node)
                    && matches!(node.kind(), k if k == LIST_EXPR || k == ARRAY_EXPR);
            }
            k if k == ARRAY_ELEMENT || k == LIST_EXPR || k == ARRAY_EXPR || k == PAREN_EXPR => node = parent,
            _ => return false,
        }
    }
    false
}

/// The value of the last plain assignment to a variable before `use_`, in the same
/// function, when it is the only assignment to it there. A variable that is bound in any
/// other way in the function, as the key or value of `foreach`, a target of `list()` or
/// `[...] =`, by reference, or by `global` or `static`, has no such value.
pub(crate) fn only_assignment(use_: SyntaxNode<'_>) -> Option<SyntaxNode<'_>> {
    let name = variable_name(use_)?;
    let scope = use_.ancestors().find(|a| FUNCTIONS.contains(&a.kind()))?;
    if scope.descendants().any(|d| variable_name(d) == Some(name) && rebound(d)) {
        return None;
    }
    let mut found = None;
    for node in scope.descendants().filter(|d| d.kind() == ASSIGN_EXPR) {
        let target = node.first_child()?;
        if variable_name(target) != Some(name) {
            continue;
        }
        let plain = node.child_tokens().next().is_some_and(|t| t.kind() == EQ);
        if found.is_some() || !plain || node.text_range().end > use_.text_range().start {
            return None;
        }
        found = node.children().nth(1);
    }
    found
}
