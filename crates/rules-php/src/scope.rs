//! The local variables of each function, method and closure, and where each is written
//! and read.
//!
//! PHP variables belong to the function they are used in, not to a block. A closure has
//! its own variables and takes others only through `use`; an arrow function sees the
//! variables of the function around it, so its uses count there, except those of its
//! own parameters. Code at the top level of a file shares its variables with every file
//! it includes, and is left out.
//!
//! A function whose variables cannot be known from its text is marked dynamic: it uses
//! variable variables (`$$name`), `extract`, `compact` with something other than string
//! literals, `get_defined_vars`, `parse_str` without a result, `eval`, or includes a file,
//! which shares the function's variables.

use std::collections::BTreeMap;

use tx0_php::kind::*;
use tx0_syntax::{NodeId, SyntaxKind, SyntaxNode, SyntaxTree};

use crate::syntax::{Call, string_value};

/// How one use of a variable touches it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Access {
    /// Gives the variable a value: `$x = 1`, `foreach (... as $x)`, `list($x) = ...`.
    Write,
    /// Reads the value.
    Read,
    /// Reads where an undefined variable is expected and harmless: in `isset`, `empty`,
    /// on the left of `??`, after `@`.
    GuardedRead,
    /// Reads and writes: `$x .= 'a'`, `$x++`, and a variable passed to a function, which
    /// may take it by reference and assign it.
    ReadWrite,
    /// Brings the variable into the function from elsewhere: a parameter, `global`,
    /// `static`, the variable of a `catch`, a variable taken by a closure's `use`.
    Binding,
}

/// One use of a variable.
#[derive(Clone, Copy, Debug)]
pub struct Use {
    pub node: NodeId,
    pub access: Access,
}

/// The variables of one function.
#[derive(Debug)]
pub struct Function {
    pub node: NodeId,
    pub dynamic: bool,
    /// Uses by name, without the dollar sign, in text order.
    pub variables: BTreeMap<String, Vec<Use>>,
    /// Names written by reference somewhere, as `$a = &$b` or `foreach ($x as &$v)`.
    pub references: Vec<String>,
}

impl Function {
    #[must_use]
    pub fn has_access(&self, name: &str, access: &[Access]) -> bool {
        self.variables.get(name).is_some_and(|uses| uses.iter().any(|u| access.contains(&u.access)))
    }
}

/// The variables of every function of a file, in text order.
#[derive(Debug, Default)]
pub struct Scopes {
    pub functions: Vec<Function>,
}

impl Scopes {
    /// Collects the variables of `functions`, the function-like nodes of a file.
    pub fn of<'a>(functions: impl Iterator<Item = SyntaxNode<'a>>) -> Self {
        let mut out = Vec::new();
        for function in functions {
            if function.kind() == ARROW_FN {
                continue;
            }
            let mut f = Function {
                node: function.id(),
                dynamic: false,
                variables: BTreeMap::new(),
                references: Vec::new(),
            };
            collect(function, &mut f);
            out.push(f);
        }
        Self { functions: out }
    }
}

fn add(f: &mut Function, node: SyntaxNode<'_>, name: &str, access: Access) {
    f.variables.entry(name.to_owned()).or_default().push(Use { node: node.id(), access });
}

fn name_of(node: SyntaxNode<'_>) -> Option<&str> {
    std::str::from_utf8(node.first_token()?.text()).ok()?.strip_prefix('$')
}

/// Walks the body of `function` and records the uses of variables, in text order. The
/// walk keeps its own list of work, so that deeply nested expressions cannot exhaust the
/// stack. Each item is a node to look at, its parent, and the parameters of the arrow
/// functions around it, whose uses are not those of the function.
fn collect(function: SyntaxNode<'_>, f: &mut Function) {
    // Lists of shadowed names; items refer to them by index.
    let mut shadows: Vec<Vec<String>> = vec![Vec::new()];
    let mut work: Vec<(SyntaxNode<'_>, SyntaxNode<'_>, usize)> = Vec::new();
    push_children(&mut work, function, 0);
    while let Some((child, node, shadow)) = work.pop() {
        let shadowed = &shadows[shadow];
        match child.kind() {
            FUNCTION_DECL | METHOD_DECL | CLASS_DECL | INTERFACE_DECL | TRAIT_DECL | ENUM_DECL => {}
            ANON_CLASS => {
                // The arguments of `new class(...)` belong to the function.
                if let Some(args) = child.child(ARG_LIST) {
                    push_children(&mut work, args, shadow);
                }
            }
            CLOSURE if child != function => {
                for var in child.child(CLOSURE_USE).into_iter().flat_map(SyntaxNode::children) {
                    let by_reference = var.child_token(AMP).is_some();
                    if let Some(v) = var.child(VARIABLE)
                        && let Some(name) = name_of(v)
                        && !shadowed.iter().any(|s| s == name)
                    {
                        add(f, v, name, if by_reference { Access::ReadWrite } else { Access::Read });
                        if by_reference {
                            f.references.push(name.to_owned());
                        }
                    }
                }
                // Parameter defaults are constant expressions; nothing else of the closure
                // is the function's.
            }
            ARROW_FN => {
                let mut inner = shadowed.clone();
                if let Some(params) = child.child(PARAM_LIST) {
                    for param in params.children() {
                        if let Some(name) = param.child(VARIABLE).and_then(name_of) {
                            inner.push(name.to_owned());
                        }
                    }
                }
                shadows.push(inner);
                let index = shadows.len() - 1;
                let start = work.len();
                for part in child.children().filter(|c| c.kind() != PARAM_LIST) {
                    work.push((part, child, index));
                }
                work[start..].reverse();
            }
            VARIABLE_VARIABLE | EVAL_EXPR | INCLUDE_EXPR => {
                f.dynamic = true;
                push_children(&mut work, child, shadow);
            }
            CALL_EXPR => {
                call(child, f);
                push_children(&mut work, child, shadow);
            }
            INTERPOLATION => {
                // `${name}` in a string reads `$name`.
                if child.first_token().is_some_and(|t| t.kind() == DOLLAR_BRACE)
                    && let Some(inner) = child.first_child().filter(|c| c.kind() == NAME_EXPR)
                {
                    let name = String::from_utf8_lossy(inner.text()).into_owned();
                    if !shadowed.contains(&name) {
                        add(f, inner, &name, Access::Read);
                    }
                    continue;
                }
                push_children(&mut work, child, shadow);
            }
            // `self::$name` names a static property, not a variable.
            VARIABLE if node.kind() == STATIC_PROPERTY && node.first_child() != Some(child) => {}
            VARIABLE => {
                if let Some(name) = name_of(child)
                    && name != "this"
                    && !shadowed.iter().any(|s| s == name)
                {
                    let access = access(child);
                    if matches!(access, Access::Write | Access::ReadWrite) && by_reference(child) {
                        f.references.push(name.to_owned());
                    }
                    add(f, child, name, access);
                }
            }
            _ => push_children(&mut work, child, shadow),
        }
    }
}

/// Pushes the children of `node` as work, in reverse, so that they come off in order.
fn push_children<'a>(
    work: &mut Vec<(SyntaxNode<'a>, SyntaxNode<'a>, usize)>,
    node: SyntaxNode<'a>,
    shadow: usize,
) {
    let start = work.len();
    work.extend(node.children().map(|c| (c, node, shadow)));
    work[start..].reverse();
}

/// Records what a call of `extract`, `compact` and the like does to the variables.
fn call(node: SyntaxNode<'_>, f: &mut Function) {
    if let Some(call) = Call::of(node) {
        match call.name() {
            "extract" | "get_defined_vars" | "func_get_args" => f.dynamic = true,
            "parse_str" | "mb_parse_str" if call.arg_count() < 2 => f.dynamic = true,
            "compact" => {
                for arg in call.args() {
                    match string_value(arg) {
                        Some(name) => add(f, arg, &name, Access::Read),
                        None => f.dynamic = true,
                    }
                }
            }
            _ => {}
        }
    }
}

/// Whether a written variable is bound by reference: `$a = &$b` binds both, and so does
/// `foreach (... as &$v)`.
fn by_reference(var: SyntaxNode<'_>) -> bool {
    let Some(parent) = var.parent() else { return false };
    match parent.kind() {
        ASSIGN_EXPR => parent.child_token(AMP).is_some(),
        FOREACH_STMT => {
            var.first_token().and_then(tx0_syntax::SyntaxToken::prev_token).is_some_and(|t| t.kind() == AMP)
        }
        _ => false,
    }
}

/// How the variable at `var` is used, from where it stands.
fn access(var: SyntaxNode<'_>) -> Access {
    let mut node = var;
    // Indexing and property access on the way up: `$a['k'] = 1` writes into `$a`, which
    // creates it; `$o->p = 1` reads `$o`.
    let mut through_index = false;
    loop {
        let Some(parent) = node.parent() else { return Access::Read };
        match parent.kind() {
            PAREN_EXPR => node = parent,
            INDEX_EXPR if parent.first_child() == Some(node) => {
                through_index = true;
                node = parent;
            }
            PROPERTY_FETCH | METHOD_CALL | STATIC_PROPERTY | STATIC_CALL | CLASS_CONST
                if parent.first_child() == Some(node) =>
            {
                return if guarded(parent) { Access::GuardedRead } else { Access::Read };
            }
            ASSIGN_EXPR if parent.first_child() == Some(node) => {
                let plain = parent.child_tokens().next().is_some_and(|t| t.kind() == EQ);
                // `$a[] = 1` creates `$a`, and compound assignments read it first.
                return if plain && !through_index { Access::Write } else { Access::ReadWrite };
            }
            ASSIGN_EXPR => {
                // `$a = &$b` creates `$b` if it does not exist.
                return if parent.child_token(AMP).is_some() && !through_index {
                    Access::ReadWrite
                } else {
                    Access::Read
                };
            }
            ARRAY_ELEMENT | ARRAY_EXPR | LIST_EXPR => {
                if in_destructuring(parent) {
                    return Access::Write;
                }
                return Access::Read;
            }
            FOREACH_STMT => {
                let subject = parent.first_child() == Some(node);
                return if subject { Access::Read } else { Access::Write };
            }
            PARAM | GLOBAL_STMT | CATCH_CLAUSE | CLOSURE_VAR => return Access::Binding,
            STATIC_VAR if parent.first_child() == Some(node) => return Access::Binding,
            PREFIX_EXPR => {
                return match parent.first_token().map(tx0_syntax::SyntaxToken::kind) {
                    Some(PLUS2 | MINUS2) => Access::ReadWrite,
                    Some(AT) => Access::GuardedRead,
                    _ => Access::Read,
                };
            }
            ARG_LIST
                if parent.parent().is_some_and(|c| {
                    matches!(c.kind(), CALL_EXPR | METHOD_CALL | STATIC_CALL | NEW_EXPR)
                }) =>
            {
                return Access::ReadWrite;
            }
            NAMED_ARG | POSTFIX_EXPR => return Access::ReadWrite,
            ISSET_EXPR | EMPTY_EXPR | UNSET_STMT => return Access::GuardedRead,
            BINARY_EXPR => {
                let coalesce = parent.child_tokens().next().is_some_and(|t| t.kind() == QUESTION2);
                return if coalesce && parent.first_child() == Some(node) {
                    Access::GuardedRead
                } else {
                    Access::Read
                };
            }
            _ => return Access::Read,
        }
    }
}

/// Whether the expression is inside `isset`, `empty` or on the left of `??`, where a
/// missing variable is expected.
fn guarded(node: SyntaxNode<'_>) -> bool {
    let mut node = node;
    while let Some(parent) = node.parent() {
        match parent.kind() {
            ISSET_EXPR | EMPTY_EXPR => return true,
            BINARY_EXPR => {
                return parent.child_tokens().next().is_some_and(|t| t.kind() == QUESTION2)
                    && parent.first_child() == Some(node);
            }
            INDEX_EXPR | PROPERTY_FETCH | PAREN_EXPR | METHOD_CALL | STATIC_PROPERTY => node = parent,
            _ => return false,
        }
    }
    false
}

/// Whether an array or list expression is the target of an assignment or `foreach`, at
/// any depth: `[$a, [$b]] = $pairs`.
fn in_destructuring(node: SyntaxNode<'_>) -> bool {
    let mut node = node;
    while let Some(parent) = node.parent() {
        match parent.kind() {
            ARRAY_ELEMENT | ARRAY_EXPR | LIST_EXPR => node = parent,
            ASSIGN_EXPR => {
                return parent.first_child() == Some(node) && matches!(node.kind(), ARRAY_EXPR | LIST_EXPR);
            }
            FOREACH_STMT => return parent.first_child() != Some(node),
            _ => return false,
        }
    }
    false
}

/// The function at `node`, if the scopes have it.
#[must_use]
pub fn function_of<'s>(scopes: &'s Scopes, node: SyntaxNode<'_>) -> Option<&'s Function> {
    scopes.functions.iter().find(|f| f.node == node.id())
}

/// The kinds the scopes are built from.
pub const KINDS: [SyntaxKind; 3] = [FUNCTION_DECL, METHOD_DECL, CLOSURE];

/// The scopes of a file, built from its function-like nodes.
#[must_use]
pub fn build(tree: &SyntaxTree, functions: Vec<NodeId>) -> Scopes {
    Scopes::of(functions.into_iter().map(|id| tree.node(id)))
}
