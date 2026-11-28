//! Names within one file: which declaration each simple name refers to, and where each
//! variable is read and written.
//!
//! Scopes follow the language: a file and a class body see all their declarations, a block
//! sees its local variables and functions from their declaration on, and a function or
//! lambda sees its parameters, a lambda without parameters its implicit `it`. Inner
//! declarations hide outer ones. A name in call position, as `f` in `f(x)`, refers to a
//! function of that name if one is visible and to a variable otherwise; other names refer
//! to variables and properties only. `this.x` without a label refers to the property `x`
//! of the innermost class body.
//!
//! Names declared in other files, inherited members and imported declarations are not
//! resolved: a rule that needs them stays silent.

use std::collections::BTreeMap;
use std::rc::Rc;

use tx0_kotlin::kind::*;
use tx0_rule::Context;
use tx0_syntax::{NodeId, SyntaxKind, SyntaxNode, SyntaxTree};

/// What declares a variable.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VarKind {
    /// A local `val` or `var`, or a variable of a destructuring declaration.
    Local,
    /// A parameter of a function or constructor.
    Param,
    /// A parameter of a primary constructor without `val` or `var`.
    ConstructorParam,
    /// A parameter of a lambda, or a variable it destructures.
    LambdaParam,
    /// The implicit `it` of a lambda without parameters.
    ImplicitIt,
    /// The variable of a `for` loop.
    LoopVar,
    /// The exception of a `catch` clause.
    CatchParam,
    /// A property of a class or object, or a constructor parameter with `val` or `var`.
    Property,
    /// A property at the top level.
    TopLevel,
    /// A named function, local or not.
    Function,
}

/// A declared name.
#[derive(Clone, Debug)]
pub struct Var {
    pub name: String,
    pub kind: VarKind,
    /// The declaring node: `PROPERTY_DECL`, `PARAM`, `DESTRUCTURING_ENTRY`, `FUN_DECL`, or
    /// the `LAMBDA_EXPR` of an implicit `it`.
    pub decl: NodeId,
    /// Declared with `var`.
    pub mutable: bool,
    /// The `NAME_REF` nodes that read it, and `this.x` member accesses.
    pub reads: Vec<NodeId>,
    /// The assignments and increments that write it.
    pub writes: Vec<NodeId>,
}

#[derive(Debug, Default)]
struct Data {
    vars: Vec<Var>,
    /// From a `NAME_REF` or `this.x` node to the variable it refers to.
    refs: BTreeMap<u32, usize>,
    /// From a declaring node to its variable.
    decls: BTreeMap<u32, usize>,
}

/// The names of a file, computed once and shared by the rules.
#[derive(Clone, Debug)]
pub struct Scopes<'a> {
    tree: &'a SyntaxTree,
    data: Rc<Data>,
}

impl<'a> Scopes<'a> {
    #[must_use]
    pub fn of(cx: &Context<'a>) -> Self {
        Self { tree: cx.tree(), data: cx.shared(|tree| Collector::new(tree).run()) }
    }

    #[must_use]
    pub fn of_tree(tree: &'a SyntaxTree) -> Self {
        Self { tree, data: Rc::new(Collector::new(tree).run()) }
    }

    /// The variable a `NAME_REF` or `this.x` node refers to.
    #[must_use]
    pub fn var_of(&self, node: SyntaxNode<'_>) -> Option<&Var> {
        self.data.refs.get(&node.id().0).map(|&i| &self.data.vars[i])
    }

    /// The variable a declaring node declares.
    #[must_use]
    pub fn declared_by(&self, decl: SyntaxNode<'_>) -> Option<&Var> {
        self.data.decls.get(&decl.id().0).map(|&i| &self.data.vars[i])
    }

    /// Every declared name, in the order of their declarations.
    pub fn vars(&self) -> impl Iterator<Item = &Var> {
        self.data.vars.iter()
    }

    /// A node of the tree.
    #[must_use]
    pub fn node(&self, id: NodeId) -> SyntaxNode<'a> {
        self.tree.node(id)
    }

    /// Whether two expressions refer to the same variable.
    #[must_use]
    pub fn same_var(&self, a: SyntaxNode<'_>, b: SyntaxNode<'_>) -> bool {
        match (self.data.refs.get(&a.id().0), self.data.refs.get(&b.id().0)) {
            (Some(x), Some(y)) => x == y,
            _ => false,
        }
    }

    /// Whether a name is declared anywhere in the file, which keeps rules from taking a local
    /// declaration for a library one.
    #[must_use]
    pub fn declares(&self, name: &str) -> bool {
        self.data.vars.iter().any(|v| v.name == name)
            || self.tree.root().descendants().any(|n| {
                matches!(n.kind(), CLASS_DECL | OBJECT_DECL | TYPEALIAS_DECL)
                    && n.child(NAME).is_some_and(|m| m.text() == name.as_bytes())
            })
    }
}

/// A scope while collecting: the names it declares so far.
struct Frame {
    names: Vec<(String, usize)>,
    class: bool,
    /// The body of a function or accessor, from which the parameters of the primary
    /// constructor of an enclosing class are not visible.
    function: bool,
}

struct Collector<'a> {
    tree: &'a SyntaxTree,
    data: Data,
    frames: Vec<Frame>,
}

/// The text of a name, without backquotes.
fn name_text(node: SyntaxNode<'_>) -> String {
    let text = String::from_utf8_lossy(node.text());
    text.trim().trim_matches('`').to_owned()
}

impl<'a> Collector<'a> {
    fn new(tree: &'a SyntaxTree) -> Self {
        Self { tree, data: Data::default(), frames: Vec::new() }
    }

    fn run(mut self) -> Data {
        let root = self.tree.root();
        self.push(false);
        self.hoist(root, VarKind::TopLevel);
        for child in root.children() {
            self.visit(child);
        }
        self.frames.pop();
        self.data
    }

    fn push(&mut self, class: bool) {
        self.frames.push(Frame { names: Vec::new(), class, function: false });
    }

    fn push_function(&mut self) {
        self.frames.push(Frame { names: Vec::new(), class: false, function: true });
    }

    fn declare(&mut self, name: String, kind: VarKind, decl: SyntaxNode<'_>, mutable: bool) {
        if name.is_empty() || name == "_" {
            return;
        }
        let index = self.data.vars.len();
        self.data.vars.push(Var {
            name: name.clone(),
            kind,
            decl: decl.id(),
            mutable,
            reads: Vec::new(),
            writes: Vec::new(),
        });
        self.data.decls.insert(decl.id().0, index);
        if let Some(frame) = self.frames.last_mut() {
            frame.names.push((name, index));
        }
    }

    /// Declares the properties and functions of a file or class body before its code runs,
    /// as they are visible throughout.
    fn hoist(&mut self, container: SyntaxNode<'_>, property: VarKind) {
        for child in container.children() {
            match child.kind() {
                PROPERTY_DECL => {
                    let mutable = child.child_token(VAR_KW).is_some();
                    if let Some(name) = child.child(NAME) {
                        self.declare(name_text(name), property, child, mutable);
                    }
                }
                FUN_DECL => {
                    if let Some(name) = child.child(NAME) {
                        self.declare(name_text(name), VarKind::Function, child, false);
                    }
                }
                _ => {}
            }
        }
    }

    fn lookup(&self, name: &str, function: bool) -> Option<usize> {
        let find = |want_function: bool| {
            let mut in_function = false;
            self.frames.iter().rev().find_map(|frame| {
                let found = frame
                    .names
                    .iter()
                    .rev()
                    .find(|(n, i)| {
                        let var = &self.data.vars[*i];
                        n == name
                            && (var.kind == VarKind::Function) == want_function
                            && !(in_function && var.kind == VarKind::ConstructorParam)
                    })
                    .map(|(_, i)| *i);
                in_function |= frame.function;
                found
            })
        };
        if function { find(true).or_else(|| find(false)) } else { find(false) }
    }

    /// The property `name` of the innermost class body.
    fn lookup_member(&self, name: &str) -> Option<usize> {
        let frame = self.frames.iter().rev().find(|f| f.class)?;
        frame
            .names
            .iter()
            .rev()
            .find(|(n, i)| n == name && self.data.vars[*i].kind == VarKind::Property)
            .map(|(_, i)| *i)
    }

    fn reference(&mut self, node: SyntaxNode<'_>, index: usize, read: bool, write: Option<SyntaxNode<'_>>) {
        self.data.refs.insert(node.id().0, index);
        if read {
            self.data.vars[index].reads.push(node.id());
        }
        if let Some(write) = write {
            self.data.vars[index].writes.push(write.id());
        }
    }

    fn visit_children(&mut self, node: SyntaxNode<'_>) {
        for child in node.children() {
            self.visit(child);
        }
    }

    fn visit(&mut self, node: SyntaxNode<'_>) {
        match node.kind() {
            CLASS_DECL | OBJECT_DECL | OBJECT_LITERAL => self.class(node),
            FUN_DECL | ANON_FUN | SECONDARY_CONSTRUCTOR => self.function(node),
            PROPERTY_DECL => self.property(node),
            BLOCK | WHEN_EXPR => {
                self.push(false);
                self.visit_children(node);
                self.frames.pop();
            }
            LAMBDA_EXPR => self.lambda(node),
            FOR_STMT => self.for_loop(node),
            CATCH_CLAUSE => {
                self.push(false);
                for child in node.children() {
                    if child.kind() == PARAM {
                        if let Some(name) = child.child(NAME) {
                            self.declare(name_text(name), VarKind::CatchParam, child, false);
                        }
                    } else {
                        self.visit(child);
                    }
                }
                self.frames.pop();
            }
            PROPERTY_ACCESSOR => {
                self.push_function();
                for param in node.child(PARAM_LIST).into_iter().flat_map(tx0_syntax::SyntaxNode::children) {
                    if let Some(name) = param.child(NAME) {
                        self.declare(name_text(name), VarKind::Param, param, false);
                    }
                }
                for child in node.children().filter(|c| c.kind() != PARAM_LIST) {
                    self.visit(child);
                }
                self.frames.pop();
            }
            NAME_REF => {
                let name = name_text(node);
                let call = node.parent().is_some_and(|p| {
                    p.kind() == CALL_EXPR && p.first_child().is_some_and(|c| c.id() == node.id())
                });
                if let Some(index) = self.lookup(&name, call) {
                    self.reference(node, index, true, None);
                }
            }
            DOT_EXPR => {
                if let Some(index) = self.this_member(node) {
                    self.reference(node, index, true, None);
                } else {
                    self.visit_children(node);
                }
            }
            ASSIGNMENT => self.assignment(node),
            POSTFIX_EXPR | PREFIX_EXPR => {
                let increments = node.child_tokens().any(|t| matches!(t.kind(), PLUS2 | MINUS2));
                match node.first_child() {
                    Some(target) if increments => self.target(target, node, true),
                    _ => self.visit_children(node),
                }
            }
            _ => self.visit_children(node),
        }
    }

    /// For `this.x` without a label: the property `x` of the innermost class.
    fn this_member(&self, node: SyntaxNode<'_>) -> Option<usize> {
        let receiver = node.first_child()?;
        if receiver.kind() != THIS_EXPR || receiver.child_token(AT).is_some() {
            return None;
        }
        let member = node.last_token()?;
        self.lookup_member(String::from_utf8_lossy(member.text()).trim_matches('`'))
    }

    /// The target of an assignment or increment: a write, and a read too for compound
    /// assignments and increments.
    fn target(&mut self, target: SyntaxNode<'_>, write: SyntaxNode<'_>, read: bool) {
        match target.kind() {
            NAME_REF => {
                let name = name_text(target);
                if let Some(index) = self.lookup(&name, false) {
                    self.reference(target, index, read, Some(write));
                }
            }
            DOT_EXPR => match self.this_member(target) {
                Some(index) => self.reference(target, index, read, Some(write)),
                None => self.visit(target),
            },
            PAREN_EXPR => {
                if let Some(inner) = target.first_child() {
                    self.target(inner, write, read);
                }
            }
            _ => self.visit(target),
        }
    }

    fn assignment(&mut self, node: SyntaxNode<'_>) {
        let mut children = node.children();
        let Some(target) = children.next() else { return };
        let compound = crate::syntax::operator(node).is_some_and(|op| op.kind() != EQ);
        // The value is evaluated before the target is written.
        for child in children {
            self.visit(child);
        }
        self.target(target, node, compound);
    }

    fn class(&mut self, node: SyntaxNode<'_>) {
        self.push(true);
        for param in crate::syntax::params(node) {
            let Some(name) = param.child(NAME) else { continue };
            let property = param.child_token(VAL_KW).is_some() || param.child_token(VAR_KW).is_some();
            let kind = if property { VarKind::Property } else { VarKind::ConstructorParam };
            self.declare(name_text(name), kind, param, param.child_token(VAR_KW).is_some());
        }
        if let Some(body) = node.child(CLASS_BODY) {
            self.hoist(body, VarKind::Property);
        }
        for child in node.children() {
            match child.kind() {
                PRIMARY_CONSTRUCTOR => {
                    // Default values of the parameters.
                    for param in child.descendants().filter(|d| d.kind() == PARAM) {
                        if let Some(value) = crate::syntax::initializer(param) {
                            self.visit(value);
                        }
                    }
                }
                CLASS_BODY => self.visit_children(child),
                _ => self.visit(child),
            }
        }
        self.frames.pop();
    }

    fn function(&mut self, node: SyntaxNode<'_>) {
        if node.kind() == FUN_DECL
            && crate::syntax::is_local(node)
            && let Some(name) = node.child(NAME)
        {
            self.declare(name_text(name), VarKind::Function, node, false);
        }
        self.push_function();
        for child in node.children() {
            match child.kind() {
                PARAM_LIST => {
                    for param in child.children().filter(|c| c.kind() == PARAM) {
                        if let Some(value) = crate::syntax::initializer(param) {
                            self.visit(value);
                        }
                        if let Some(name) = param.child(NAME) {
                            self.declare(name_text(name), VarKind::Param, param, false);
                        }
                    }
                }
                MODIFIERS | NAME | TYPE_PARAMS | RECEIVER_TYPE => {}
                _ if crate::syntax::is_type(child.kind()) => {}
                _ => self.visit(child),
            }
        }
        self.frames.pop();
    }

    fn property(&mut self, node: SyntaxNode<'_>) {
        let local = crate::syntax::is_local(node);
        for child in node.children() {
            match child.kind() {
                NAME | DESTRUCTURING | MODIFIERS | TYPE_PARAMS | RECEIVER_TYPE => {}
                _ if crate::syntax::is_type(child.kind()) => {}
                _ => self.visit(child),
            }
        }
        if !local {
            return;
        }
        let mutable = node.child_token(VAR_KW).is_some();
        if let Some(name) = node.child(NAME) {
            self.declare(name_text(name), VarKind::Local, node, mutable);
        }
        self.destructured(node, VarKind::Local, mutable);
    }

    fn destructured(&mut self, node: SyntaxNode<'_>, kind: VarKind, mutable: bool) {
        for entry in node.child(DESTRUCTURING).into_iter().flat_map(tx0_syntax::SyntaxNode::children) {
            if entry.kind() == DESTRUCTURING_ENTRY
                && let Some(name) = entry.child(NAME)
            {
                self.declare(name_text(name), kind, entry, mutable);
            }
        }
    }

    fn lambda(&mut self, node: SyntaxNode<'_>) {
        self.push(false);
        match node.child(LAMBDA_PARAMS) {
            Some(params) => {
                for param in params.children().filter(|c| c.kind() == PARAM) {
                    if let Some(name) = param.child(NAME) {
                        self.declare(name_text(name), VarKind::LambdaParam, param, false);
                    }
                    self.destructured(param, VarKind::LambdaParam, false);
                }
            }
            None => self.declare("it".to_owned(), VarKind::ImplicitIt, node, false),
        }
        for child in node.children().filter(|c| c.kind() != LAMBDA_PARAMS) {
            self.visit(child);
        }
        self.frames.pop();
    }

    fn for_loop(&mut self, node: SyntaxNode<'_>) {
        let param = node.child(PARAM);
        let close = node.child_token(R_PAREN).map_or(u32::MAX, |t| t.text_range().start);
        // The iterated expression is outside the loop's scope.
        for child in node.children() {
            if child.kind() != PARAM && child.text_range().end <= close {
                self.visit(child);
            }
        }
        self.push(false);
        if let Some(param) = param {
            if let Some(name) = param.child(NAME) {
                self.declare(name_text(name), VarKind::LoopVar, param, false);
            }
            self.destructured(param, VarKind::LoopVar, false);
        }
        for child in node.children() {
            if child.kind() != PARAM && child.text_range().end > close {
                self.visit(child);
            }
        }
        self.frames.pop();
    }
}

/// Whether a node kind declares a scope of its own, for rules that walk scopes.
#[must_use]
pub fn opens_scope(kind: SyntaxKind) -> bool {
    matches!(kind, BLOCK | LAMBDA_EXPR | FUN_DECL | ANON_FUN | CLASS_BODY | FOR_STMT | CATCH_CLAUSE)
}
