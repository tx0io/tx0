//! Name resolution of local variables within one Rust file.
//!
//! [`Scopes::of`] walks a file once and records which binding each simple name in an
//! expression refers to, under Rust's scoping of local variables:
//!
//! - A `let` binding is visible from the end of its statement to the end of its block, and
//!   hides earlier bindings of the same name. The initializer and the `else` block of a
//!   `let`-`else` still see the earlier ones.
//! - Parameters of functions and closures, and `self`, are visible in the body.
//! - The bindings of a pattern in a `match` arm are visible in its guard and body; those of
//!   a `for` loop in its body; those of `if let` and `while let` in the rest of the
//!   condition and the blocks of the `if` or `while`.
//! - A nested function is an item: the locals around it are not visible in it.
//!
//! A name in a pattern that starts with an uppercase letter is taken to be a constant or a
//! unit variant, as Rust's naming conventions have it, not a new binding. Names that no
//! local binding reaches, such as statics, constants, functions and names inside macro
//! input the parser does not read, are left unresolved.

use std::collections::BTreeMap;
use std::rc::Rc;

use tx0_rule::Context;
use tx0_rust::kind::*;
use tx0_syntax::{NodeId, SyntaxNode, SyntaxTree, WalkEvent};

use crate::syntax::simple_name;

/// A local variable, parameter or `self`.
#[derive(Clone, Debug)]
pub struct Binding {
    pub name: String,
    /// The `NAME` node that declares it.
    pub decl: NodeId,
    pub mutable: bool,
    pub kind: BindingKind,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BindingKind {
    Let,
    Param,
    SelfParam,
    Pattern,
}

/// What the local names of a file refer to.
#[derive(Debug, Default)]
pub struct Scopes {
    bindings: Vec<Binding>,
    /// Path expressions by node, with the binding they refer to.
    resolved: BTreeMap<NodeId, usize>,
    /// The `NAME` nodes of bindings, with their index.
    by_decl: BTreeMap<NodeId, usize>,
    uses: Vec<Vec<NodeId>>,
}

/// A scope while walking: the bindings visible in it by name, and whether it is the body
/// of an item, beyond which names are not looked up.
struct Frame {
    names: Vec<(String, usize)>,
    barrier: bool,
    node: NodeId,
}

impl Scopes {
    /// The scopes of the file of `cx`, computed once per file.
    pub fn of(cx: &Context<'_>) -> Rc<Self> {
        cx.shared(Self::new)
    }

    #[must_use]
    pub fn new(tree: &SyntaxTree) -> Self {
        let mut scopes = Self::default();
        let mut stack: Vec<Frame> = vec![Frame { names: Vec::new(), barrier: true, node: tree.root().id() }];
        for event in tree.root().preorder() {
            match event {
                WalkEvent::Enter(node) => scopes.enter(node, &mut stack),
                WalkEvent::Leave(node) => scopes.leave(node, &mut stack),
                WalkEvent::Token(_) => {}
            }
        }
        scopes
    }

    fn enter(&mut self, node: SyntaxNode<'_>, stack: &mut Vec<Frame>) {
        let kind = node.kind();
        match kind {
            FN => stack.push(Frame { names: Vec::new(), barrier: true, node: node.id() }),
            BLOCK | CLOSURE_EXPR | MATCH_ARM | IF_EXPR | WHILE_EXPR | FOR_EXPR => {
                stack.push(Frame { names: Vec::new(), barrier: false, node: node.id() });
            }
            _ => {}
        }
        match kind {
            SELF_PARAM => {
                if let Some(name) = node.child(NAME) {
                    let mutable = node.child_token(MUT_KW).is_some();
                    self.bind(stack, name, mutable, BindingKind::SelfParam);
                }
            }
            PARAM if node.parent().is_some_and(|p| p.kind() == PARAM_LIST || p.kind() == CLOSURE_PARAMS) => {
                self.bind_pattern(stack, node, BindingKind::Param);
            }
            MATCH_ARM => {
                if let Some(pattern) = node.children().find(|c| c.kind() != ATTR) {
                    self.bind_pattern(stack, pattern, BindingKind::Pattern);
                }
            }
            BLOCK if node.parent().is_some_and(|p| p.kind() == FOR_EXPR) => {
                let for_expr = node.parent().expect("checked");
                if let Some(pattern) = for_expr.first_child() {
                    self.bind_pattern(stack, pattern, BindingKind::Pattern);
                }
            }
            PATH_EXPR => {
                if let Some(name) = simple_name(node)
                    && let Some(index) = lookup(stack, name)
                {
                    self.resolved.insert(node.id(), index);
                    self.uses[index].push(node.id());
                }
            }
            _ => {}
        }
    }

    fn leave(&mut self, node: SyntaxNode<'_>, stack: &mut Vec<Frame>) {
        match node.kind() {
            FN | BLOCK | CLOSURE_EXPR | MATCH_ARM | IF_EXPR | WHILE_EXPR | FOR_EXPR => {
                if stack.last().is_some_and(|f| f.node == node.id()) {
                    stack.pop();
                }
            }
            LET_STMT | LET_EXPR => {
                if let Some(pattern) = node.children().find(|c| c.kind() != ATTR) {
                    let kind = if node.kind() == LET_STMT { BindingKind::Let } else { BindingKind::Pattern };
                    self.bind_pattern(stack, pattern, kind);
                }
            }
            _ => {}
        }
    }

    /// Binds the names a pattern declares in the innermost scope.
    fn bind_pattern(&mut self, stack: &mut [Frame], pattern: SyntaxNode<'_>, kind: BindingKind) {
        let pats = std::iter::once(pattern).chain(pattern.descendants());
        let idents: Vec<SyntaxNode<'_>> = pats
            .filter(|n| n.kind() == IDENT_PAT)
            // Not the patterns inside a nested closure or block in a const pattern.
            .filter(|n| {
                *n == pattern || !n.ancestors().take_while(|a| *a != pattern).any(|a| a.kind() == BLOCK)
            })
            .collect();
        for ident in idents {
            let Some(name) = ident.child(NAME) else { continue };
            let text = name.text();
            let constant =
                text.first().is_some_and(u8::is_ascii_uppercase) && ident.child_token(AT).is_none();
            if constant && ident.child_token(MUT_KW).is_none() && ident.child_token(REF_KW).is_none() {
                continue;
            }
            let mutable = ident.child_token(MUT_KW).is_some();
            self.bind(stack, name, mutable, kind);
        }
    }

    fn bind(&mut self, stack: &mut [Frame], name: SyntaxNode<'_>, mutable: bool, kind: BindingKind) {
        let text = String::from_utf8_lossy(name.text()).into_owned();
        let index = self.bindings.len();
        self.bindings.push(Binding { name: text.clone(), decl: name.id(), mutable, kind });
        self.uses.push(Vec::new());
        self.by_decl.insert(name.id(), index);
        if let Some(frame) = stack.last_mut() {
            frame.names.push((text, index));
        }
    }

    /// The binding a path expression refers to, if it is a local name.
    #[must_use]
    pub fn binding_of(&self, expr: SyntaxNode<'_>) -> Option<&Binding> {
        self.resolved.get(&expr.id()).map(|&i| &self.bindings[i])
    }

    /// The index of the binding a path expression refers to.
    #[must_use]
    pub fn binding_index(&self, expr: SyntaxNode<'_>) -> Option<usize> {
        self.resolved.get(&expr.id()).copied()
    }

    /// The binding declared by a `NAME` node.
    #[must_use]
    pub fn declared(&self, name: SyntaxNode<'_>) -> Option<usize> {
        self.by_decl.get(&name.id()).copied()
    }

    /// The path expressions that refer to a binding, in text order.
    #[must_use]
    pub fn uses(&self, binding: usize) -> &[NodeId] {
        self.uses.get(binding).map_or(&[], Vec::as_slice)
    }

    #[must_use]
    pub fn binding(&self, index: usize) -> &Binding {
        &self.bindings[index]
    }
}

fn lookup(stack: &[Frame], name: &str) -> Option<usize> {
    for frame in stack.iter().rev() {
        if let Some((_, index)) = frame.names.iter().rev().find(|(n, _)| n == name) {
            return Some(*index);
        }
        if frame.barrier {
            return None;
        }
    }
    None
}
