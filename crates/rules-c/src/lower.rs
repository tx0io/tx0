//! Lowering C function bodies to the shared IR.
//!
//! [`Lowered::new`] turns every function definition of a tree into a [`Body`]. The tree is
//! the file as written, or the expanded tree of its translation unit (see
//! [`crate::unit`]), where macros are gone and the code is what the compiler sees.
//!
//! Local variables and parameters of scalar and pointer type become SSA values. A local
//! declared without an initializer starts as the undefined constant, so that reads before
//! any assignment show up in [`tx0_dataflow::undefined_reads`]. A local whose address is
//! taken, or whose type the file does not show, lives in a cell instead, read and written
//! through [`Place::Cell`]; it never starts undefined. Arrays and structs declared in a
//! block are storage: an allocation that `a[i]`, `s.f` and `&s` work on. Static locals,
//! globals and names the tree does not declare are places of their own,
//! [`Place::Global`]. `p->f` is a field of the value `p`, `*p` a [`Place::Deref`] of it,
//! `a[i]` an element of the value `a` with its index.
//!
//! Control flow follows the statements: `if`, `while`, `do`, `for`, `switch` with its
//! case labels as the arms of a [`Terminator::Switch`] and fall-through between them,
//! `break`, `continue`, `goto` and labels, `return`, the short-circuit operators and the
//! conditional operator. Conditions are lowered as branches, operand by operand, so that
//! an analysis sees each test on its own edge. Calls of functions that do not return,
//! such as `exit`, `abort` and `longjmp`, end their block as [`Terminator::Unreachable`],
//! and so does the failing side of `assert`. A call through a name is a static call of
//! that name; any other call goes through its value.
//!
//! A cast passes its operand on, except that a cast of the literal `0` and the name
//! `NULL`, where the tree does not declare it, are the null constant. `sizeof` and
//! `_Alignof` do not evaluate their operand and give an unknown number.
//!
//! What is not understood is lowered as an opaque operation over the values it reads, and
//! marks the body [`BodyFlags::OPAQUE`]: statements the parser read as macro uses, inline
//! assembly, computed `goto`, case labels that are not directly in the body of their
//! `switch`, and, in the file as written, functions with conditional directives inside,
//! of whose branches only some were read.

// Lowering names most node kinds; importing them all reads better than listing them.
#![allow(clippy::wildcard_imports)]

use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use tx0_c::kind::*;
use tx0_ir::{
    BlockId, Body, BodyFlags, BodyKind, Builder, Callee, Constant, Edge, FuncKey, OpKind, ParamKind, Place,
    Span, Terminator, ValueId, Var,
};
use tx0_rule::Context;
use tx0_syntax::{NodeId, SyntaxNode, SyntaxTree};

use crate::scope::{DeclKind, Scopes, Target};
use crate::syntax::{CONDITIONALS, DECLARATORS, char_literal, declarator_name, int_literal, unparen};
use crate::types::{Base, decl_type};

/// How deeply statements and expressions may nest before the rest is lowered as opaque.
const MAX_DEPTH: u32 = 160;

/// Functions that never return to their caller.
pub(crate) const NORETURN: &[&[u8]] = &[
    b"exit",
    b"_exit",
    b"_Exit",
    b"quick_exit",
    b"abort",
    b"longjmp",
    b"siglongjmp",
    b"_longjmp",
    b"__builtin_unreachable",
    b"__builtin_trap",
    b"__builtin_abort",
    b"__assert_fail",
    b"__assert_rtn",
    b"__assert",
    b"err",
    b"errx",
    b"verr",
    b"verrx",
    b"pthread_exit",
    b"thrd_exit",
    b"unreachable",
    // Project conventions for reporting a fatal error, declared not to return in headers
    // that a file without its translation unit does not see.
    b"fatal",
    b"fatalx",
    b"fatal_f",
    b"fatal_fr",
    b"die",
    b"errexit",
    b"panic",
    b"BUG",
];

/// The bodies of one tree.
#[derive(Debug, Default)]
pub struct Lowered {
    /// In the order of their function definitions.
    pub bodies: Vec<LoweredBody>,
}

/// A body with the `FUNCTION_DEF` it comes from.
#[derive(Debug)]
pub struct LoweredBody {
    pub node: NodeId,
    pub body: Body,
}

/// The bodies of the expanded tree, kept apart from those of the file's own tree.
#[derive(Debug)]
pub(crate) struct ExpandedBodies(pub(crate) Lowered);

impl Lowered {
    /// Lowers every function definition of a tree.
    #[must_use]
    pub fn new(tree: &SyntaxTree) -> Self {
        let options = Options { expanded: false, noreturn: noreturn_names_of_tree(tree) };
        lower_tree(tree, &Scopes::new(tree), &options)
    }

    /// Lowers every function definition of a tree whose names are already resolved.
    #[must_use]
    pub fn with_scopes(tree: &SyntaxTree, scopes: &Scopes<'_>, options: &Options) -> Self {
        lower_tree(tree, scopes, options)
    }

    /// The bodies of the file a rule is checking, lowered once for all rules that ask.
    #[must_use]
    pub fn of(cx: &Context<'_>) -> Rc<Self> {
        let scopes = Scopes::of(cx);
        cx.shared(|tree| {
            let options = Options { expanded: false, noreturn: noreturn_names_of_tree(tree) };
            lower_tree(tree, &scopes, &options)
        })
    }

    /// The body lowered from a `FUNCTION_DEF`.
    #[must_use]
    pub fn body(&self, node: NodeId) -> Option<&Body> {
        let i = self.bodies.binary_search_by_key(&node, |b| b.node).ok()?;
        Some(&self.bodies[i].body)
    }
}

/// How a tree is lowered.
#[derive(Clone, Debug, Default)]
pub struct Options {
    /// The tree is the expanded tree of a translation unit, with no directives and no
    /// macro uses left.
    pub expanded: bool,
    /// Functions declared not to return, besides those of the C library.
    pub noreturn: Vec<Vec<u8>>,
}

fn lower_tree(tree: &SyntaxTree, scopes: &Scopes<'_>, options: &Options) -> Lowered {
    let mut out = Vec::new();
    let mut names: HashMap<String, u32> = HashMap::new();
    let effectful = if options.expanded { Vec::new() } else { effectful_macros(tree.root()) };
    // The builder of the last body, kept for its buffers.
    let mut spare = None;
    for def in function_definitions(tree.root()) {
        let Some(body) = def.child(COMPOUND_STMT) else { continue };
        let name = def
            .children()
            .find(|c| DECLARATORS.contains(&c.kind()))
            .and_then(declarator_name)
            .map(|t| String::from_utf8_lossy(t.text()).into_owned())
            .unwrap_or_default();
        let count = names.entry(name.clone()).or_insert(0);
        *count += 1;
        let path = if *count > 1 { format!("{name}.{}", *count - 1) } else { name };
        let lowered = if !options.expanded && opaque_as_written(scopes, &effectful, def) {
            opaque_body(def, &path, &mut spare)
        } else {
            Fn::lower(scopes, def, body, &path, options, &mut spare)
        };
        out.push(LoweredBody { node: def.id(), body: lowered });
    }
    out.sort_by_key(|b| b.node);
    Lowered { bodies: out }
}

/// Whether a function as written has something the lowering would only mark opaque: a
/// conditional directive, an include or a definition of a macro, a statement or argument the parser
/// read as a macro use, inline assembly, a syntax error, a call of a macro of the file, or
/// the name of a macro of the file that assigns or jumps. Such functions are not
/// lowered at all, which spares the work.
/// `effectful` is sorted, as [`effectful_macros`] gives it.
fn opaque_as_written(scopes: &Scopes<'_>, effectful: &[Vec<u8>], def: SyntaxNode<'_>) -> bool {
    def.descendants().any(|n| {
        let kind = n.kind();
        CONDITIONALS.contains(&kind)
            || [
                MACRO_STMT,
                MACRO_ARG,
                ASM_STMT,
                DEFINE_DIRECTIVE,
                UNDEF_DIRECTIVE,
                INCLUDE_DIRECTIVE,
                tx0_syntax::SyntaxKind::ERROR,
            ]
            .contains(&kind)
            || (kind == CALL_EXPR
                && n.first_child().is_some_and(|c| c.kind() == NAME_REF && scopes.is_macro(c.text())))
            || (kind == NAME_REF && effectful.binary_search_by(|m| m.as_slice().cmp(n.text())).is_ok())
    })
}

/// The macros defined at the top level of a file whose bodies assign, increment or jump,
/// so that using one by its name, as `wait_for(done)` does, may change variables or leave
/// the function.
fn effectful_macros(root: SyntaxNode<'_>) -> Vec<Vec<u8>> {
    let mut out = Vec::new();
    for define in root.children().filter(|c| c.kind() == DEFINE_DIRECTIVE) {
        let Some(name) = define.child(NAME).and_then(SyntaxNode::first_token) else { continue };
        let effect = define.child(MACRO_BODY).is_some_and(|body| {
            body.tokens().any(|t| {
                matches!(
                    t.text(),
                    b"=" | b"+="
                        | b"-="
                        | b"*="
                        | b"/="
                        | b"%="
                        | b"&="
                        | b"|="
                        | b"^="
                        | b"<<="
                        | b">>="
                        | b"++"
                        | b"--"
                        | b"return"
                        | b"goto"
                        | b"break"
                        | b"continue"
                )
            })
        });
        if effect {
            out.push(name.text().to_vec());
        }
    }
    out.sort();
    out.dedup();
    out
}

/// A builder for a new function body: the spare one, reset, or a new one.
fn builder(spare: &mut Option<Builder>, key: FuncKey, def: SyntaxNode<'_>) -> Builder {
    match spare.take() {
        Some(mut b) => {
            b.reset(key, BodyKind::Function, span(def));
            b
        }
        None => Builder::new(key, BodyKind::Function, span(def)),
    }
}

/// A body that stands for a function the lowering does not understand.
fn opaque_body(def: SyntaxNode<'_>, path: &str, spare: &mut Option<Builder>) -> Body {
    let key = FuncKey { package: "".into(), path: path.into() };
    let mut b = builder(spare, key, def);
    b.set_flag(BodyFlags::OPAQUE);
    b.terminate(b.entry(), Terminator::Unreachable, span(def));
    let body = b.build().unwrap_or_else(|_| unreachable!("a single terminated block"));
    *spare = Some(b);
    body
}

/// The function definitions at the top level of a tree, and inside `extern "C"`-like
/// blocks the parser may nest them in.
fn function_definitions(root: SyntaxNode<'_>) -> impl Iterator<Item = SyntaxNode<'_>> {
    root.children().filter(|n| n.kind() == FUNCTION_DEF)
}

fn span(node: SyntaxNode<'_>) -> Span {
    let range = node.text_range();
    Span::new(range.start, range.end)
}

/// How a local variable or parameter is kept.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Storage {
    /// An SSA variable.
    Value,
    /// An SSA variable holding the pointer to a cell with the value.
    Cell,
    /// An array or struct: an SSA variable holding the address of its storage.
    Object,
    /// A static local: a place of its own.
    Static,
}

/// A statement that `break` leaves, and `continue` continues if it is a loop.
#[derive(Clone, Copy, Debug)]
struct Breakable {
    exit: BlockId,
    next: Option<BlockId>,
}

/// Where an assignment goes.
#[derive(Clone, Copy, Debug)]
enum Lhs<'a> {
    /// A local variable or parameter, by its declaration node, with its name.
    Local(NodeId, &'a [u8]),
    Place(Place),
    Opaque,
}

/// The lowering of one body.
struct Fn<'a, 's> {
    scopes: &'s Scopes<'a>,
    options: &'s Options,
    b: Builder,
    cur: BlockId,
    vars: HashMap<NodeId, (Var, Storage)>,
    storage: HashMap<NodeId, Storage>,
    breakables: Vec<Breakable>,
    labels: HashMap<Vec<u8>, BlockId>,
    placed: HashSet<Vec<u8>>,
    /// The locals declared so far by name, for names that a macro use before them keeps
    /// name resolution from settling, as `ASSERT(p);` may declare `p` as far as the
    /// syntax shows.
    by_name: HashMap<Vec<u8>, NodeId>,
    /// Inside the arguments of something that may be a macro, where `&&`, `||` and `?:`
    /// are lowered without branches.
    flat: u32,
    /// The `sizeof` and similar expressions so far.
    sizes: u32,
    /// The local variables declared without a value so far, with their names.
    uninitialized: Vec<(NodeId, &'a [u8])>,
    /// Blocks of labels placed a second time, sealed at the end.
    unnamed: Vec<BlockId>,
    depth: u32,
}

impl<'a, 's> Fn<'a, 's> {
    fn lower(
        scopes: &'s Scopes<'a>,
        def: SyntaxNode<'a>,
        body: SyntaxNode<'a>,
        path: &str,
        options: &'s Options,
        spare: &mut Option<Builder>,
    ) -> Body {
        let key = FuncKey { package: "".into(), path: path.into() };
        let mut f = Fn {
            scopes,
            options,
            b: builder(spare, key.clone(), def),
            cur: BlockId::ENTRY,
            vars: HashMap::new(),
            storage: storage_of(scopes, def),
            breakables: Vec::new(),
            labels: HashMap::new(),
            placed: HashSet::new(),
            by_name: HashMap::new(),
            flat: 0,
            sizes: 0,
            uninitialized: Vec::new(),
            unnamed: Vec::new(),
            depth: 0,
        };
        f.cur = f.b.entry();
        let tokens = def.token_ids().len();
        f.b.reserve(tokens / 2, tokens / 16);
        if def.descendants().any(|n| n.kind() == tx0_syntax::SyntaxKind::ERROR) {
            f.b.set_flag(BodyFlags::SYNTAX_ERRORS);
            f.b.set_flag(BodyFlags::OPAQUE);
        }
        if !options.expanded && body.descendants().any(|n| CONDITIONALS.contains(&n.kind())) {
            f.b.set_flag(BodyFlags::OPAQUE);
        }
        f.parameters(def);
        f.statement(body);
        let end = Span::new(body.text_range().end.saturating_sub(1), body.text_range().end);
        f.b.terminate(f.cur, Terminator::Return(Vec::new()), end);
        let mut labels: Vec<BlockId> = f.labels.values().copied().collect();
        labels.append(&mut f.unnamed);
        for label in labels {
            if !f.b.is_terminated(label) {
                f.b.terminate(label, Terminator::Unreachable, Span::default());
            }
            f.b.seal(label);
        }
        let mut b = f.b;
        let body = b.build().unwrap_or_else(|_| {
            b.reset(key, BodyKind::Function, span(def));
            b.set_flag(BodyFlags::OPAQUE);
            b.terminate(b.entry(), Terminator::Unreachable, span(def));
            b.build().unwrap_or_else(|_| unreachable!("a single terminated block"))
        });
        *spare = Some(b);
        body
    }

    // Blocks.

    fn new_block(&mut self, node: SyntaxNode<'_>) -> BlockId {
        self.b.new_block(span(node))
    }

    /// Continues in a block that nothing jumps to, after a statement that leaves.
    fn dead(&mut self) {
        let block = self.b.new_block(Span::default());
        self.b.seal(block);
        self.cur = block;
    }

    fn jump(&mut self, target: BlockId, at: Span) {
        self.b.terminate(self.cur, Terminator::Goto(Edge::to(target)), at);
    }

    fn opaque(&mut self, what: &str, args: Vec<ValueId>, at: Span) -> ValueId {
        self.b.set_flag(BodyFlags::OPAQUE);
        let sym = self.b.intern(what);
        self.b.op(self.cur, OpKind::Opaque(sym), args, at)
    }

    fn constant(&mut self, value: Constant, at: Span) -> ValueId {
        self.b.constant(self.cur, value, at)
    }

    fn global(&mut self, name: &[u8]) -> Place {
        Place::Global(self.b.intern(&String::from_utf8_lossy(name)))
    }

    // Variables.

    fn parameters(&mut self, def: SyntaxNode<'a>) {
        let Some(declarator) = def.children().find(|c| DECLARATORS.contains(&c.kind())) else { return };
        // The parameter list of the function's own declarator: the innermost function
        // declarator on the way from the declarator to the name, not one inside a
        // parameter.
        let mut own = None;
        let mut node = declarator;
        loop {
            if node.kind() == FUNCTION_DECLARATOR {
                own = Some(node);
            }
            match node.children().find(|c| DECLARATORS.contains(&c.kind()) && c.kind() != NAME) {
                Some(next) => node = next,
                None => break,
            }
        }
        let Some(list) = own.and_then(|f| f.child(PARAM_LIST)) else { return };
        for param in list.children().filter(|c| c.kind() == PARAM) {
            let name = param
                .children()
                .find(|c| DECLARATORS.contains(&c.kind()))
                .and_then(declarator_name)
                .map(|t| String::from_utf8_lossy(t.text()).into_owned());
            let Some(name) = name else { continue };
            let value = self.b.add_param(&name, ParamKind::Positional, span(param));
            self.declare(param.id(), &name, Some(value), span(param));
        }
        if list.child_token(DOT3).is_some() {
            self.b.add_param("...", ParamKind::Rest, span(list));
        }
    }

    /// Gives a declared variable its first value.
    fn declare(&mut self, decl: NodeId, name: &str, value: Option<ValueId>, at: Span) {
        self.by_name.insert(name.as_bytes().to_vec(), decl);
        let storage = self.storage.get(&decl).copied().unwrap_or(Storage::Value);
        let value_or = |f: &mut Self, fallback: fn(&mut Self, Span) -> ValueId| match value {
            Some(value) => value,
            None => fallback(f, at),
        };
        if let Some(&(var, storage)) = self.vars.get(&decl) {
            // Used before, through a `goto` into its scope.
            match storage {
                Storage::Value => {
                    let value = value_or(self, |f, at| f.constant(Constant::Undef, at));
                    self.b.write_var(var, self.cur, value);
                }
                Storage::Cell => {
                    let value = value_or(self, |f, at| f.b.alloc(f.cur, None, at));
                    let cell = self.b.read_var(var, self.cur);
                    self.b.store(self.cur, Place::Cell(cell), value, at);
                }
                Storage::Object | Storage::Static => {}
            }
            return;
        }
        let var = self.b.new_var(name);
        // Cells and storage exist from the start of the function, so that a `goto` past
        // the declaration still finds them.
        match storage {
            Storage::Value => {
                let value = value_or(self, |f, at| f.constant(Constant::Undef, at));
                self.b.write_var(var, self.cur, value);
            }
            Storage::Cell => {
                let value = value_or(self, |f, at| f.b.alloc(f.cur, None, at));
                let cell = self.b.alloc(BlockId::ENTRY, None, at);
                self.b.write_var(var, BlockId::ENTRY, cell);
                self.b.store(self.cur, Place::Cell(cell), value, at);
            }
            Storage::Object => {
                let object = self.b.alloc(BlockId::ENTRY, None, at);
                self.b.write_var(var, BlockId::ENTRY, object);
            }
            Storage::Static => {}
        }
        self.vars.insert(decl, (var, storage));
    }

    /// The variable of a declaration, made on first use for a name read before its
    /// declaration was lowered, as after a `goto` into its scope.
    fn var(&mut self, decl: NodeId, name: &[u8]) -> (Var, Storage) {
        if let Some(found) = self.vars.get(&decl) {
            return *found;
        }
        // Read before its declaration was lowered, as through a `goto` into its scope, or
        // declared where the lowering did not see it: memory of unknown content.
        let storage = match self.storage.get(&decl).copied().unwrap_or(Storage::Cell) {
            Storage::Value => Storage::Cell,
            other => other,
        };
        let var = self.b.new_var(&String::from_utf8_lossy(name));
        if matches!(storage, Storage::Cell | Storage::Object) {
            // Storage that exists from the start of the function.
            let cell = self.b.alloc(BlockId::ENTRY, None, Span::default());
            self.b.write_var(var, BlockId::ENTRY, cell);
        }
        self.vars.insert(decl, (var, storage));
        (var, storage)
    }

    fn read_local(&mut self, decl: NodeId, name: &[u8], at: Span) -> ValueId {
        match self.var(decl, name) {
            (var, Storage::Value | Storage::Object) => self.b.read_var(var, self.cur),
            (var, Storage::Cell) => {
                let cell = self.b.read_var(var, self.cur);
                self.b.load(self.cur, Place::Cell(cell), at)
            }
            (_, Storage::Static) => {
                let place = self.static_place(decl, name);
                self.b.load(self.cur, place, at)
            }
        }
    }

    fn static_place(&mut self, decl: NodeId, name: &[u8]) -> Place {
        let mut text = String::from_utf8_lossy(name).into_owned();
        text.push('#');
        text.push_str(&decl.0.to_string());
        Place::Global(self.b.intern(&text))
    }

    fn assign(&mut self, lhs: Lhs<'a>, value: ValueId, at: Span) {
        match lhs {
            Lhs::Local(decl, name) => match self.var(decl, name) {
                (var, Storage::Value) => self.b.write_var(var, self.cur, value),
                (var, Storage::Cell) => {
                    let cell = self.b.read_var(var, self.cur);
                    self.b.store(self.cur, Place::Cell(cell), value, at);
                }
                (var, Storage::Object) => {
                    let object = self.b.read_var(var, self.cur);
                    self.b.store(self.cur, Place::Deref(object), value, at);
                }
                (_, Storage::Static) => {
                    let place = self.static_place(decl, name);
                    self.b.store(self.cur, place, value, at);
                }
            },
            Lhs::Place(place) => self.b.store(self.cur, place, value, at),
            Lhs::Opaque => {
                self.opaque("assign", vec![value], at);
            }
        }
    }

    // Statements.

    fn statements(&mut self, nodes: impl Iterator<Item = SyntaxNode<'a>>) {
        for node in nodes {
            self.statement(node);
        }
    }

    #[allow(clippy::too_many_lines, reason = "one arm per kind of statement")]
    fn statement(&mut self, node: SyntaxNode<'a>) {
        if self.depth > MAX_DEPTH {
            self.opaque("too deep", Vec::new(), span(node));
            return;
        }
        self.depth += 1;
        let kind = node.kind();
        let at = span(node);
        match kind {
            k if k == COMPOUND_STMT => self.statements(node.children()),
            k if k == DECLARATION => self.declaration(node),
            k if k == EXPR_STMT => {
                if let Some(expr) = node.first_child() {
                    self.expr(expr);
                }
            }
            k if k == IF_STMT => {
                let mut parts = node.children();
                let (Some(cond), Some(then)) = (parts.next(), parts.next()) else {
                    self.opaque("if", Vec::new(), at);
                    self.depth -= 1;
                    return;
                };
                let otherwise = parts.next();
                let then_block = self.new_block(then);
                let else_block = otherwise.map(|e| self.new_block(e));
                let join = self.new_block(node);
                self.branch(cond, then_block, else_block.unwrap_or(join));
                self.b.seal(then_block);
                self.cur = then_block;
                self.statement(then);
                self.jump(join, at);
                if let (Some(block), Some(otherwise)) = (else_block, otherwise) {
                    self.b.seal(block);
                    self.cur = block;
                    self.statement(otherwise);
                    self.jump(join, at);
                }
                self.b.seal(join);
                self.cur = join;
            }
            k if k == WHILE_STMT => {
                let mut parts = node.children();
                let (Some(cond), Some(body)) = (parts.next(), parts.next()) else {
                    self.opaque("while", Vec::new(), at);
                    self.depth -= 1;
                    return;
                };
                let head = self.new_block(cond);
                let body_block = self.new_block(body);
                let exit = self.new_block(node);
                self.jump(head, at);
                self.cur = head;
                self.branch(cond, body_block, exit);
                self.b.seal(body_block);
                self.cur = body_block;
                self.breakables.push(Breakable { exit, next: Some(head) });
                self.statement(body);
                self.breakables.pop();
                self.jump(head, at);
                self.b.seal(head);
                self.b.seal(exit);
                self.cur = exit;
            }
            k if k == DO_STMT => {
                let mut parts = node.children();
                let (Some(body), Some(cond)) = (parts.next(), parts.next()) else {
                    self.opaque("do", Vec::new(), at);
                    self.depth -= 1;
                    return;
                };
                let body_block = self.new_block(body);
                let test = self.new_block(cond);
                let exit = self.new_block(node);
                self.jump(body_block, at);
                self.cur = body_block;
                self.breakables.push(Breakable { exit, next: Some(test) });
                self.statement(body);
                self.breakables.pop();
                self.jump(test, at);
                self.b.seal(test);
                self.cur = test;
                let cond = if cond.kind() == CALL_EXPR && node.child_token(WHILE_KW).is_none() {
                    // `do ... while likely(x);`
                    cond.child(ARG_LIST).and_then(tx0_syntax::SyntaxNode::first_child).unwrap_or(cond)
                } else {
                    cond
                };
                self.branch(cond, body_block, exit);
                self.b.seal(body_block);
                self.b.seal(exit);
                self.cur = exit;
            }
            k if k == FOR_STMT => self.for_statement(node),
            k if k == SWITCH_STMT => self.switch(node),
            k if k == BREAK_STMT => {
                if let Some(target) = self.breakables.last().map(|b| b.exit) {
                    self.jump(target, at);
                    self.dead();
                }
            }
            k if k == CONTINUE_STMT => {
                if let Some(target) = self.breakables.iter().rev().find_map(|b| b.next) {
                    self.jump(target, at);
                    self.dead();
                }
            }
            k if k == RETURN_STMT => {
                let values = match node.first_child() {
                    Some(expr) => vec![self.expr(expr)],
                    None => Vec::new(),
                };
                self.b.terminate(self.cur, Terminator::Return(values), at);
                self.dead();
            }
            k if k == GOTO_STMT => {
                if let Some(label) = node.child(NAME).and_then(tx0_syntax::SyntaxNode::first_token) {
                    let target = self.label(label.text(), node);
                    self.jump(target, at);
                    self.dead();
                } else {
                    let args: Vec<ValueId> = node.first_child().map(|e| self.expr(e)).into_iter().collect();
                    self.opaque("computed goto", args, at);
                    self.b.terminate(self.cur, Terminator::Unreachable, at);
                    self.dead();
                }
            }
            k if k == LABELED_STMT => {
                for label in node.children() {
                    if label.kind() == LABEL {
                        if let Some(name) = label.child(NAME).and_then(tx0_syntax::SyntaxNode::first_token) {
                            let target = self.place_label(name.text(), label);
                            self.jump(target, at);
                            self.cur = target;
                        }
                    } else if label.kind() == CASE_LABEL || label.kind() == DEFAULT_LABEL {
                        // Case labels outside the body of their switch.
                        self.opaque("case label", Vec::new(), span(label));
                    } else {
                        self.statement(label);
                    }
                }
            }
            k if k == EMPTY_STMT || k == STATIC_ASSERT || k == LOCAL_LABEL_DECL || k == FUNCTION_DEF => {}
            k if crate::syntax::is_directive(k) => {}
            k if k == ASM_STMT => {
                let reason = self.b.intern("asm");
                self.b.effect(self.cur, tx0_ir::Inst::Havoc { reason }, at);
                self.b.set_flag(BodyFlags::OPAQUE);
            }
            _ => {
                let args: Vec<ValueId> = node
                    .children()
                    .filter(|c| !crate::syntax::is_statement(c.kind()))
                    .map(|c| self.expr(c))
                    .collect();
                self.opaque("statement", args, at);
                for inner in node.children().filter(|c| crate::syntax::is_statement(c.kind())) {
                    self.statement(inner);
                }
            }
        }
        self.depth -= 1;
    }

    /// The block of a label where the label stands. A name placed twice, as by the local
    /// labels of GNU C in two statement expressions, gets a block of its own the second
    /// time, which no `goto` reaches.
    fn place_label(&mut self, name: &[u8], node: SyntaxNode<'_>) -> BlockId {
        if !self.placed.insert(name.to_vec()) {
            let block = self.new_block(node);
            self.unnamed.push(block);
            return block;
        }
        self.label(name, node)
    }

    fn label(&mut self, name: &[u8], node: SyntaxNode<'_>) -> BlockId {
        if let Some(block) = self.labels.get(name) {
            return *block;
        }
        let block = self.new_block(node);
        self.labels.insert(name.to_vec(), block);
        block
    }

    fn declaration(&mut self, node: SyntaxNode<'a>) {
        let typedef = node.child(SPECIFIERS).is_some_and(|s| s.child_token(TYPEDEF_KW).is_some());
        if typedef {
            return;
        }
        for init in node.children().filter(|c| c.kind() == INIT_DECLARATOR) {
            let Some(declarator) = init.first_child() else { continue };
            let derived = crate::types::derivations(declarator);
            if derived.as_ref().is_some_and(|d| d.first() == Some(&crate::types::Derived::Function)) {
                continue;
            }
            let name = declarator_name(declarator).map(|t| String::from_utf8_lossy(t.text()).into_owned());
            let at = span(init);
            let initializer =
                init.child_token(EQ).and_then(|_| init.children().last()).filter(|c| *c != declarator);
            let storage = self.storage.get(&init.id()).copied();
            // A variable bound to a register with `asm("sp")` holds what the register does.
            let bound = init.children().any(|c| c.kind() == ASM_LABEL);
            let object = matches!(storage, Some(Storage::Object | Storage::Static));
            let value = match initializer {
                None if bound => Some(self.b.intrinsic(self.cur, "register", Vec::new(), at)),
                Some(list) if list.kind() == INITIALIZER_LIST => {
                    self.initializer_list(list);
                    (!object).then(|| self.b.alloc(self.cur, None, at))
                }
                Some(expr) => Some(self.expr(expr)),
                None => match storage {
                    Some(Storage::Value) => {
                        if let Some(token) = declarator_name(declarator) {
                            self.uninitialized.push((init.id(), token.text()));
                        }
                        Some(self.constant(Constant::Undef, at))
                    }
                    _ if object => None,
                    _ => Some(self.b.alloc(self.cur, None, at)),
                },
            };
            let Some(name) = name else { continue };
            match storage {
                Some(Storage::Static) => {
                    self.by_name.insert(name.as_bytes().to_vec(), init.id());
                    self.vars.insert(init.id(), (self.b.new_var(&name), Storage::Static));
                }
                Some(Storage::Object) if initializer.is_some_and(|i| i.kind() != INITIALIZER_LIST) => {
                    // `struct s v = other;` copies into the storage.
                    self.declare(init.id(), &name, None, at);
                    let (var, _) = self.var(init.id(), name.as_bytes());
                    let object = self.b.read_var(var, self.cur);
                    if let Some(value) = value {
                        self.b.store(self.cur, Place::Deref(object), value, at);
                    }
                }
                _ => self.declare(init.id(), &name, value, at),
            }
        }
    }

    fn initializer_list(&mut self, list: SyntaxNode<'a>) {
        for item in list.children() {
            match item.kind() {
                k if k == INITIALIZER_LIST => self.initializer_list(item),
                k if k == DESIGNATED_INIT => {
                    if let Some(value) = item.children().last() {
                        if value.kind() == INITIALIZER_LIST {
                            self.initializer_list(value);
                        } else if value.kind() != FIELD_DESIGNATOR && value.kind() != ARRAY_DESIGNATOR {
                            self.expr(value);
                        }
                    }
                }
                _ => {
                    self.expr(item);
                }
            }
        }
    }

    fn for_statement(&mut self, node: SyntaxNode<'a>) {
        let at = span(node);
        // The parts in order, with `None` for those left out: init, condition, step, body.
        let mut init = None;
        let mut cond = None;
        let mut step = None;
        let mut body = None;
        let mut semicolons = 0;
        for element in node.elements() {
            match element {
                tx0_syntax::Element::Token(t) if t.kind() == SEMICOLON => semicolons += 1,
                tx0_syntax::Element::Node(n) if n.kind() == DECLARATION => {
                    init = Some(n);
                    semicolons += 1;
                }
                tx0_syntax::Element::Node(n) if crate::syntax::is_directive(n.kind()) => {}
                tx0_syntax::Element::Node(n) => match semicolons {
                    0 => init = Some(n),
                    1 => cond = Some(n),
                    _ if crate::syntax::is_statement(n.kind()) => body = Some(n),
                    _ => step = Some(n),
                },
                tx0_syntax::Element::Token(_) => {}
            }
        }
        if let Some(init) = init {
            if init.kind() == DECLARATION {
                self.declaration(init);
            } else {
                self.expr(init);
            }
        }
        let head = self.new_block(node);
        let body_block = self.new_block(node);
        let next = self.new_block(node);
        let exit = self.new_block(node);
        self.jump(head, at);
        self.cur = head;
        match cond {
            Some(cond) => self.branch(cond, body_block, exit),
            None => self.jump(body_block, at),
        }
        self.b.seal(body_block);
        self.cur = body_block;
        self.breakables.push(Breakable { exit, next: Some(next) });
        if let Some(body) = body {
            self.statement(body);
        }
        self.breakables.pop();
        self.jump(next, at);
        self.b.seal(next);
        self.cur = next;
        if let Some(step) = step {
            self.expr(step);
        }
        self.jump(head, at);
        self.b.seal(head);
        self.b.seal(exit);
        self.cur = exit;
    }

    fn switch(&mut self, node: SyntaxNode<'a>) {
        let at = span(node);
        let mut parts = node.children();
        let (Some(on), Some(body)) = (parts.next(), parts.next()) else {
            self.opaque("switch", Vec::new(), at);
            return;
        };
        let value = self.expr(on);
        let statements: Vec<SyntaxNode<'a>> =
            if body.kind() == COMPOUND_STMT { body.children().collect() } else { vec![body] };
        let exit = self.new_block(node);
        let mut arms: Vec<(Constant, Edge)> = Vec::new();
        let mut default = None;
        let mut targets: Vec<Option<BlockId>> = Vec::new();
        for stmt in &statements {
            let mut target = None;
            if stmt.kind() == LABELED_STMT {
                for label in stmt.children() {
                    if label.kind() == CASE_LABEL {
                        let block = *target.get_or_insert_with(|| self.b.new_block(span(label)));
                        let constant = case_constant(label);
                        arms.push((constant, Edge::to(block)));
                    } else if label.kind() == DEFAULT_LABEL {
                        let block = *target.get_or_insert_with(|| self.b.new_block(span(label)));
                        default = Some(block);
                    }
                }
            }
            targets.push(target);
        }
        let default_block = default.unwrap_or(exit);
        self.b.terminate(
            self.cur,
            Terminator::Switch { on: value, arms, default: Edge::to(default_block) },
            at,
        );
        self.dead();
        self.breakables.push(Breakable { exit, next: None });
        for (stmt, target) in statements.into_iter().zip(targets) {
            match target {
                Some(block) => {
                    self.jump(block, span(stmt));
                    self.b.seal(block);
                    self.cur = block;
                    for part in stmt.children() {
                        if part.kind() == LABEL {
                            if let Some(name) = part.child(NAME).and_then(tx0_syntax::SyntaxNode::first_token)
                            {
                                let label = self.place_label(name.text(), part);
                                self.jump(label, span(part));
                                self.cur = label;
                            }
                        } else if part.kind() != CASE_LABEL && part.kind() != DEFAULT_LABEL {
                            self.statement(part);
                        }
                    }
                }
                None => self.statement(stmt),
            }
        }
        self.breakables.pop();
        self.jump(exit, at);
        self.b.seal(exit);
        self.cur = exit;
    }

    // Conditions.

    /// Lowers a condition as branches to `then` and `otherwise`, operand by operand for
    /// `&&`, `||` and `!`. Ends the current block.
    fn branch(&mut self, cond: SyntaxNode<'a>, then: BlockId, otherwise: BlockId) {
        let cond = expected(unparen(cond));
        let at = span(cond);
        if self.depth < MAX_DEPTH {
            if cond.kind() == PREFIX_EXPR
                && cond.child_token(BANG).is_some()
                && let Some(inner) = cond.first_child()
            {
                self.depth += 1;
                self.branch(inner, otherwise, then);
                self.depth -= 1;
                return;
            }
            if let Some(op) = crate::syntax::operation(cond).filter(|_| cond.kind() == BINARY_EXPR) {
                let and = op.op() == AMP2;
                if and || op.op() == PIPE2 {
                    let middle = self.new_block(op.right);
                    self.depth += 1;
                    if and {
                        self.branch(op.left, middle, otherwise);
                    } else {
                        self.branch(op.left, then, middle);
                    }
                    self.b.seal(middle);
                    self.cur = middle;
                    self.branch(op.right, then, otherwise);
                    self.depth -= 1;
                    return;
                }
            }
        }
        // `while (1)` and `do ... while (0)` go one way only.
        if let Some(constant) = crate::facts::constant(cond) {
            self.jump(if constant != 0 { then } else { otherwise }, at);
            return;
        }
        let value = self.expr(cond);
        self.b.terminate(
            self.cur,
            Terminator::Branch { cond: value, then: Edge::to(then), else_: Edge::to(otherwise) },
            at,
        );
    }

    // Expressions.

    fn expr(&mut self, node: SyntaxNode<'a>) -> ValueId {
        let at = span(node);
        if self.depth > MAX_DEPTH {
            return self.opaque("too deep", Vec::new(), at);
        }
        self.depth += 1;
        let kind = node.kind();
        let value = match kind {
            k if k == PAREN_EXPR => match node.first_child() {
                Some(inner) => self.expr(inner),
                None => self.opaque("parentheses", Vec::new(), at),
            },
            k if k == LITERAL => self.literal(node),
            k if k == STRING_CONCAT => {
                let text = crate::syntax::literal_string(node).unwrap_or_default();
                self.constant(Constant::Str(text.into_boxed_slice()), at)
            }
            k if k == NAME_REF => self.name(node),
            k if k == BINARY_EXPR => self.binary(node),
            k if k == ASSIGN_EXPR => self.assignment(node),
            k if k == PREFIX_EXPR => self.prefix(node),
            k if k == POSTFIX_EXPR => {
                let Some(operand) = node.first_child() else {
                    self.depth -= 1;
                    return self.opaque("postfix", Vec::new(), at);
                };
                let lhs = self.lhs(operand);
                let old = self.read(lhs, operand);
                let one = self.constant(Constant::Int(1), at);
                let op = if node.child_token(PLUS2).is_some() { OpKind::Add } else { OpKind::Sub };
                let new = self.b.op(self.cur, op, vec![old, one], at);
                self.assign(lhs, new, at);
                old
            }
            k if k == CALL_EXPR => self.call(node),
            k if k == FIELD_EXPR || k == INDEX_EXPR => {
                let lhs = self.lhs(node);
                self.read(lhs, node)
            }
            k if k == CAST_EXPR => {
                let Some(operand) = node.children().last().filter(|c| c.kind() != TYPE_NAME) else {
                    self.depth -= 1;
                    return self.opaque("cast", Vec::new(), at);
                };
                let pointer = node
                    .child(TYPE_NAME)
                    .is_some_and(|t| t.children().any(|c| c.kind() == POINTER_DECLARATOR));
                if pointer && crate::facts::constant(operand) == Some(0) {
                    self.constant(Constant::Null, at)
                } else {
                    self.expr(operand)
                }
            }
            k if k == SIZEOF_EXPR || k == ALIGNOF_EXPR || k == BUILTIN_EXPR => {
                // A number of its own for each, numbered in source order, since two of them
                // need not be equal.
                self.sizes += 1;
                self.constant(Constant::Number(format!("size#{}", self.sizes).into()), at)
            }
            k if k == CONDITIONAL_EXPR => self.conditional(node),
            k if k == STMT_EXPR => {
                let mut last = None;
                if let Some(block) = node.child(COMPOUND_STMT) {
                    let children: Vec<SyntaxNode<'a>> = block.children().collect();
                    let (init, tail) = match children.split_last() {
                        Some((tail, init)) if tail.kind() == EXPR_STMT => (init.to_vec(), Some(*tail)),
                        _ => (children.clone(), None),
                    };
                    self.statements(init.into_iter());
                    last = tail.and_then(tx0_syntax::SyntaxNode::first_child).map(|e| self.expr(e));
                }
                match last {
                    Some(value) => value,
                    None => self.constant(Constant::Zero, at),
                }
            }
            k if k == COMPOUND_LITERAL => {
                if let Some(list) = node.child(INITIALIZER_LIST) {
                    self.initializer_list(list);
                }
                self.b.alloc(self.cur, None, at)
            }
            k if k == INITIALIZER_LIST => {
                self.initializer_list(node);
                self.b.alloc(self.cur, None, at)
            }
            _ => {
                let args: Vec<ValueId> = node
                    .children()
                    .filter(|c| c.kind() != TYPE_NAME && !crate::syntax::is_statement(c.kind()))
                    .map(|c| self.expr(c))
                    .collect();
                self.opaque(kind_name(kind), args, at)
            }
        };
        self.depth -= 1;
        value
    }

    fn literal(&mut self, node: SyntaxNode<'a>) -> ValueId {
        let at = span(node);
        let Some(token) = node.first_token() else { return self.opaque("literal", Vec::new(), at) };
        let text = token.text();
        let constant = match token.kind() {
            k if k == INT_LITERAL => match int_literal(text).and_then(|(v, _, _)| i64::try_from(v).ok()) {
                Some(v) => Constant::Int(v),
                None => Constant::Number(String::from_utf8_lossy(text).into()),
            },
            k if k == CHAR_LITERAL => match char_literal(text).and_then(|v| i64::try_from(v).ok()) {
                Some(v) => Constant::Int(v),
                None => Constant::Number(String::from_utf8_lossy(text).into()),
            },
            k if k == STRING_LITERAL => {
                let text = crate::syntax::literal_string(node).unwrap_or_default();
                Constant::Str(text.into_boxed_slice())
            }
            k if k == TRUE_KW => Constant::Bool(true),
            k if k == FALSE_KW => Constant::Bool(false),
            k if k == NULLPTR_KW => Constant::Null,
            _ => Constant::Number(String::from_utf8_lossy(text).into()),
        };
        self.constant(constant, at)
    }

    fn name(&mut self, node: SyntaxNode<'a>) -> ValueId {
        let at = span(node);
        let text = node.text();
        match self.scopes.resolve(node) {
            Target::Decl(decl) => match decl.kind {
                DeclKind::Local | DeclKind::Parameter | DeclKind::StaticLocal => {
                    self.read_local(decl.node.id(), text, at)
                }
                DeclKind::Function => {
                    let sym = self.b.intern(&String::from_utf8_lossy(text));
                    self.constant(Constant::Func(sym), at)
                }
                DeclKind::Enumerator => {
                    self.constant(Constant::Number(String::from_utf8_lossy(text).into()), at)
                }
                _ => {
                    let place = self.global(text);
                    self.b.load(self.cur, place, at)
                }
            },
            Target::Unknown if text == b"NULL" => self.constant(Constant::Null, at),
            Target::Unknown if self.by_name.contains_key(text) => {
                let decl = self.by_name[text];
                self.read_local(decl, text, at)
            }
            _ => {
                let place = self.global(text);
                self.b.load(self.cur, place, at)
            }
        }
    }

    /// Where an expression assigns to.
    fn lhs(&mut self, node: SyntaxNode<'a>) -> Lhs<'a> {
        let node = unparen(node);
        match node.kind() {
            k if k == NAME_REF => match self.scopes.resolve(node) {
                Target::Decl(decl) => match decl.kind {
                    DeclKind::Local | DeclKind::Parameter | DeclKind::StaticLocal => {
                        Lhs::Local(decl.node.id(), node.text())
                    }
                    _ => Lhs::Place(self.global(node.text())),
                },
                Target::Unknown if self.by_name.contains_key(node.text()) => {
                    Lhs::Local(self.by_name[node.text()], node.text())
                }
                _ => Lhs::Place(self.global(node.text())),
            },
            k if k == FIELD_EXPR => {
                let (Some(base), Some(field)) = (node.first_child(), node.child(NAME)) else {
                    return Lhs::Opaque;
                };
                let base = self.expr(base);
                let field = self.b.intern(&String::from_utf8_lossy(field.text()));
                Lhs::Place(Place::Field { base, field })
            }
            k if k == INDEX_EXPR => {
                let mut parts = node.children();
                let (Some(base), Some(index)) = (parts.next(), parts.next()) else { return Lhs::Opaque };
                let base = self.expr(base);
                let key = self.expr(index);
                Lhs::Place(Place::Index { base, key: Some(key) })
            }
            k if k == PREFIX_EXPR && node.child_token(STAR).is_some() => match node.first_child() {
                Some(pointer) => {
                    let pointer = self.expr(pointer);
                    Lhs::Place(Place::Deref(pointer))
                }
                None => Lhs::Opaque,
            },
            _ => {
                let value = self.expr(node);
                self.opaque("lvalue", vec![value], span(node));
                Lhs::Opaque
            }
        }
    }

    /// Whether a name certainly calls a function, not a macro that may assign the
    /// variables it is given: a function of the C library or of the file, as the rules
    /// know them, or one the path analysis models.
    fn known(&self, name: &[u8]) -> bool {
        if self.scopes.is_macro(name) {
            return false;
        }
        crate::rules::known_function(self.scopes, name)
            || std::str::from_utf8(name).is_ok_and(|n| crate::paths::models(n) && !self.scopes.mentions(name))
    }

    /// The values of the local variables an expression names, read without evaluating the
    /// expression.
    fn mentioned(&mut self, node: SyntaxNode<'a>) -> Vec<ValueId> {
        let names: Vec<SyntaxNode<'a>> = node.descendants().filter(|n| n.kind() == NAME_REF).collect();
        let mut out = Vec::new();
        for name in names {
            if let Lhs::Local(decl, text) = self.plain_local(name) {
                out.push(self.read_local(decl, text, span(name)));
            }
        }
        out
    }

    /// The local variable an expression names, if it is only that.
    fn plain_local(&self, node: SyntaxNode<'a>) -> Lhs<'a> {
        let node = unparen(node);
        if node.kind() != NAME_REF {
            return Lhs::Opaque;
        }
        match self.scopes.resolve(node) {
            Target::Decl(decl) if matches!(decl.kind, DeclKind::Local | DeclKind::Parameter) => {
                Lhs::Local(decl.node.id(), node.text())
            }
            Target::Unknown if self.by_name.contains_key(node.text()) => {
                Lhs::Local(self.by_name[node.text()], node.text())
            }
            _ => Lhs::Opaque,
        }
    }

    fn read(&mut self, lhs: Lhs<'a>, node: SyntaxNode<'a>) -> ValueId {
        let at = span(node);
        match lhs {
            Lhs::Local(decl, name) => self.read_local(decl, name, at),
            Lhs::Place(place) => self.b.load(self.cur, place, at),
            Lhs::Opaque => self.opaque("read", Vec::new(), at),
        }
    }

    fn binary(&mut self, node: SyntaxNode<'a>) -> ValueId {
        let at = span(node);
        let Some(op) = crate::syntax::operation(node) else {
            let args: Vec<ValueId> = node.children().map(|c| self.expr(c)).collect();
            return self.opaque("binary", args, at);
        };
        let k = op.op();
        if (k == AMP2 || k == PIPE2) && self.flat > 0 {
            // The right operand runs only on some paths: only the variables it names
            // count as read.
            let mut args = vec![self.expr(op.left)];
            args.extend(self.mentioned(op.right));
            return self.b.intrinsic(self.cur, "macro", args, at);
        }
        if k == AMP2 || k == PIPE2 {
            // The value of `a && b`: a block parameter set on each way out.
            let then = self.new_block(node);
            let otherwise = self.new_block(node);
            let join = self.new_block(node);
            self.branch(node, then, otherwise);
            let var = self.b.new_var("");
            self.b.seal(then);
            self.cur = then;
            let one = self.constant(Constant::Int(1), at);
            self.b.write_var(var, self.cur, one);
            self.jump(join, at);
            self.b.seal(otherwise);
            self.cur = otherwise;
            let zero = self.constant(Constant::Int(0), at);
            self.b.write_var(var, self.cur, zero);
            self.jump(join, at);
            self.b.seal(join);
            self.cur = join;
            return self.b.read_var(var, join);
        }
        if k == COMMA {
            self.expr(op.left);
            return self.expr(op.right);
        }
        let left = self.expr(op.left);
        let right = self.expr(op.right);
        let Some(op) = binary_op(k) else { return self.opaque("operator", vec![left, right], at) };
        self.b.op(self.cur, op, vec![left, right], at)
    }

    fn assignment(&mut self, node: SyntaxNode<'a>) -> ValueId {
        let at = span(node);
        let Some(op) = crate::syntax::operation(node) else {
            let args: Vec<ValueId> = node.children().map(|c| self.expr(c)).collect();
            return self.opaque("assignment", args, at);
        };
        let k = op.op();
        if k == EQ {
            let value = self.expr(op.right);
            let lhs = self.lhs(op.left);
            self.assign(lhs, value, at);
            return value;
        }
        let lhs = self.lhs(op.left);
        let old = self.read(lhs, op.left);
        let right = self.expr(op.right);
        let value = match compound_op(k) {
            Some(kind) => self.b.op(self.cur, kind, vec![old, right], at),
            None => self.opaque("compound assignment", vec![old, right], at),
        };
        self.assign(lhs, value, at);
        value
    }

    fn prefix(&mut self, node: SyntaxNode<'a>) -> ValueId {
        let at = span(node);
        let Some(operand) = node.first_child() else { return self.opaque("prefix", Vec::new(), at) };
        let Some(op) = node.first_token().map(tx0_syntax::SyntaxToken::kind) else {
            return self.opaque("prefix", Vec::new(), at);
        };
        match op {
            k if k == STAR => {
                let lhs = self.lhs(node);
                self.read(lhs, node)
            }
            k if k == AMP => self.address(operand),
            k if k == PLUS2 || k == MINUS2 => {
                let lhs = self.lhs(operand);
                let old = self.read(lhs, operand);
                let one = self.constant(Constant::Int(1), at);
                let kind = if k == PLUS2 { OpKind::Add } else { OpKind::Sub };
                let new = self.b.op(self.cur, kind, vec![old, one], at);
                self.assign(lhs, new, at);
                new
            }
            k if k == BANG => {
                let value = self.expr(operand);
                self.b.op(self.cur, OpKind::Not, vec![value], at)
            }
            k if k == MINUS => {
                let value = self.expr(operand);
                self.b.op(self.cur, OpKind::Neg, vec![value], at)
            }
            k if k == TILDE => {
                let value = self.expr(operand);
                self.b.op(self.cur, OpKind::BitNot, vec![value], at)
            }
            k if k == AMP2 => {
                // The address of a label, `&&label`.
                self.constant(Constant::Number("label".into()), at)
            }
            _ => self.expr(operand),
        }
    }

    /// The address of an lvalue: the cell or storage of a variable, or an address
    /// computed from a place, which is not a read of it.
    fn address(&mut self, operand: SyntaxNode<'a>) -> ValueId {
        let at = span(operand);
        let inner = unparen(operand);
        if inner.kind() == NAME_REF {
            if let Target::Decl(decl) = self.scopes.resolve(inner) {
                if matches!(decl.kind, DeclKind::Local | DeclKind::Parameter) {
                    let (var, storage) = self.var(decl.node.id(), inner.text());
                    if matches!(storage, Storage::Cell | Storage::Object) {
                        return self.b.read_var(var, self.cur);
                    }
                }
                if decl.kind == DeclKind::Function {
                    let sym = self.b.intern(&String::from_utf8_lossy(inner.text()));
                    return self.constant(Constant::Func(sym), at);
                }
            }
            return self.b.intrinsic(self.cur, "address", Vec::new(), at);
        }
        if inner.kind() == PREFIX_EXPR
            && inner.child_token(STAR).is_some()
            && let Some(pointer) = inner.first_child()
        {
            return self.expr(pointer);
        }
        let mut args = Vec::new();
        self.place_parts(inner, &mut args);
        self.b.intrinsic(self.cur, "address", args, at)
    }

    /// The values an address of a place is computed from, without reading the place:
    /// `&p->a.b[i]` needs `p` and `i`, and reads neither `p->a` nor `p->a.b`.
    fn place_parts(&mut self, place: SyntaxNode<'a>, out: &mut Vec<ValueId>) {
        let place = unparen(place);
        match place.kind() {
            k if k == FIELD_EXPR => {
                let Some(base) = place.first_child() else { return };
                if place.child_token(ARROW).is_some() {
                    out.push(self.expr(base));
                } else {
                    self.place_parts(base, out);
                }
            }
            k if k == INDEX_EXPR => {
                let mut parts = place.children();
                if let Some(base) = parts.next() {
                    self.place_parts(base, out);
                }
                for index in parts {
                    out.push(self.expr(index));
                }
            }
            k if k == PREFIX_EXPR && place.child_token(STAR).is_some() => {
                if let Some(pointer) = place.first_child() {
                    out.push(self.expr(pointer));
                }
            }
            _ => out.push(self.expr(place)),
        }
    }

    fn conditional(&mut self, node: SyntaxNode<'a>) -> ValueId {
        let at = span(node);
        let parts: Vec<SyntaxNode<'a>> = node.children().collect();
        if self.flat > 0 {
            // Only the condition runs on every path; of the rest, only the variables they
            // name count as read.
            let mut args: Vec<ValueId> = parts.first().map(|c| self.expr(*c)).into_iter().collect();
            for part in parts.iter().skip(1) {
                args.extend(self.mentioned(*part));
            }
            return self.b.intrinsic(self.cur, "macro", args, at);
        }
        let (cond, yes, no) = match parts.as_slice() {
            [cond, yes, no] => (*cond, Some(*yes), *no),
            [cond, no] => (*cond, None, *no),
            _ => {
                let args: Vec<ValueId> = parts.iter().map(|p| self.expr(*p)).collect();
                return self.opaque("conditional", args, at);
            }
        };
        let var = self.b.new_var("");
        let then = self.new_block(node);
        let otherwise = self.new_block(node);
        let join = self.new_block(node);
        if yes.is_some() {
            self.branch(cond, then, otherwise);
        } else {
            // `a ?: b` gives `a` itself when it is true.
            let value = self.expr(cond);
            self.b.write_var(var, self.cur, value);
            self.b.terminate(
                self.cur,
                Terminator::Branch { cond: value, then: Edge::to(then), else_: Edge::to(otherwise) },
                at,
            );
        }
        self.b.seal(then);
        self.cur = then;
        if let Some(yes) = yes {
            let value = self.expr(yes);
            self.b.write_var(var, self.cur, value);
        }
        self.jump(join, at);
        self.b.seal(otherwise);
        self.cur = otherwise;
        let value = self.expr(no);
        self.b.write_var(var, self.cur, value);
        self.jump(join, at);
        self.b.seal(join);
        self.cur = join;
        self.b.read_var(var, join)
    }

    fn call(&mut self, node: SyntaxNode<'a>) -> ValueId {
        let at = span(node);
        let Some(callee) = node.first_child() else { return self.opaque("call", Vec::new(), at) };
        // A name that is a variable is called through it, unless the variable cannot hold
        // a function, as `max = max(a, b)` calls a macro of the same name.
        let named = (callee.kind() == NAME_REF
            && !matches!(self.scopes.resolve(callee), Target::Decl(d) if d.is_object() && may_hold_function(&d)))
        .then(|| callee.text());
        let arguments: Vec<SyntaxNode<'a>> = node
            .child(ARG_LIST)
            .map(|list| list.children().filter(|c| !crate::syntax::is_directive(c.kind())).collect())
            .unwrap_or_default();
        if named == Some(b"assert") && arguments.len() == 1 {
            // `assert(c)` stops the program where `c` is false.
            let pass = self.new_block(node);
            let fail = self.new_block(node);
            self.branch(arguments[0], pass, fail);
            self.b.seal(fail);
            self.cur = fail;
            self.b.terminate(self.cur, Terminator::Unreachable, at);
            self.b.seal(pass);
            self.cur = pass;
            return self.constant(Constant::Zero, at);
        }
        if !self.options.expanded && named.is_some_and(|n| self.scopes.is_macro(n)) {
            // A macro of the file may assign any variable it can name.
            self.b.set_flag(BodyFlags::OPAQUE);
        }
        let callee_value = match named {
            Some(name) => Callee::Static(self.b.intern(&String::from_utf8_lossy(name))),
            None => Callee::Value(self.expr(callee)),
        };
        let mut args = Vec::with_capacity(arguments.len());
        for argument in arguments {
            if argument.kind() == TYPE_NAME {
                continue;
            }
            if argument.kind() == MACRO_ARG {
                self.b.set_flag(BodyFlags::OPAQUE);
                continue;
            }
            // In the file as written, an unknown name may be a macro that assigns the
            // variable it is given rather than reading it.
            let maybe_macro = !self.options.expanded && !named.is_some_and(|n| self.known(n));
            if maybe_macro && let Lhs::Local(decl, name) = self.plain_local(argument) {
                let old = self.read_local(decl, name, span(argument));
                let value = self.b.intrinsic(self.cur, "macro", vec![old], at);
                self.assign(Lhs::Local(decl, name), value, at);
                args.push(value);
                continue;
            }
            // What a possible macro is given may not be evaluated as a C expression at
            // all: it may be a type for `sizeof`, as `*p` in `alloc_obj(dev, *p)`, or an
            // assertion that compiles to nothing. Unless it changes something, only the
            // variables it names count as read; if it does, it is evaluated, with no paths
            // split inside it.
            if maybe_macro && !changes_anything(argument) {
                let read = self.mentioned(argument);
                args.push(self.b.intrinsic(self.cur, "macro", read, at));
                continue;
            }
            if maybe_macro {
                self.flat += 1;
            }
            args.push(self.expr(argument));
            if maybe_macro {
                self.flat -= 1;
            }
        }
        let (block, results) = self.b.call(self.cur, callee_value, args, 1, None, at);
        self.cur = block;
        if !self.options.expanded && named.is_some_and(|n| macro_name(n) && !self.known(n)) {
            // A macro of a header, by its name in capitals, may assign variables it does
            // not name, as `CMD(id)` assigning `ret` does: those declared without a value
            // are no longer known to be undefined.
            for (decl, name) in self.uninitialized.clone() {
                if self.vars.contains_key(&decl) {
                    let value = self.b.intrinsic(self.cur, "macro", Vec::new(), at);
                    self.assign(Lhs::Local(decl, name), value, at);
                }
            }
        }
        if named.is_some_and(|n| NORETURN.contains(&n) || self.options.noreturn.iter().any(|r| r == n)) {
            self.b.terminate(self.cur, Terminator::Unreachable, at);
            self.dead();
        }
        results[0]
    }
}

/// Whether a name is spelled as the macros of headers usually are: capitals, digits and
/// underscores, with at least one letter.
fn macro_name(name: &[u8]) -> bool {
    name.iter().any(u8::is_ascii_uppercase)
        && name.iter().all(|b| b.is_ascii_uppercase() || b.is_ascii_digit() || *b == b'_')
}

/// Whether a variable may hold a function to call: a pointer to a function, or a type
/// name the file does not show.
fn may_hold_function(decl: &crate::scope::Decl<'_>) -> bool {
    use crate::types::Derived;
    let Some(declarator) = decl.declarator else { return true };
    match crate::types::derivations(declarator).as_deref() {
        Some([Derived::Pointer { .. }, Derived::Function, ..] | [Derived::Function, ..]) | None => true,
        // A type name of a header may be a pointer to a function.
        Some([]) => decl.specifiers.is_some_and(|s| s.children().any(|c| c.kind() == TYPEDEF_NAME)),
        Some(_) => false,
    }
}

/// Whether an expression assigns, increments or decrements anything, or calls something.
fn changes_anything(node: SyntaxNode<'_>) -> bool {
    std::iter::once(node).chain(node.descendants()).any(|n| {
        let kind = n.kind();
        kind == ASSIGN_EXPR
            || kind == CALL_EXPR
            || kind == STMT_EXPR
            || ((kind == PREFIX_EXPR || kind == POSTFIX_EXPR)
                && n.child_tokens().any(|t| t.kind() == PLUS2 || t.kind() == MINUS2))
    })
}

/// The condition inside `likely(c)`, `unlikely(c)` and `__builtin_expect(c, v)`, which
/// have the value of `c`; other conditions as they are.
fn expected(cond: SyntaxNode<'_>) -> SyntaxNode<'_> {
    let mut cond = cond;
    for _ in 0..4 {
        let Some(call) = crate::syntax::Call::of(cond) else { break };
        if ![&b"likely"[..], b"unlikely", b"__builtin_expect"].contains(&call.name()) {
            break;
        }
        match call.args.children().next() {
            Some(inner) => cond = unparen(inner),
            None => break,
        }
    }
    cond
}

/// The constant of a case label, if it is an integer or character literal.
fn case_constant(label: SyntaxNode<'_>) -> Constant {
    let values: Vec<SyntaxNode<'_>> = label.children().collect();
    match values.as_slice() {
        [value] => match crate::facts::constant(*value).and_then(|v| i64::try_from(v).ok()) {
            Some(v) => Constant::Int(v),
            None => Constant::Number(cxt_text(*value).into()),
        },
        _ => Constant::Number(cxt_text(label).into()),
    }
}

/// The tokens of a node joined by single spaces.
fn cxt_text(node: SyntaxNode<'_>) -> String {
    let parts: Vec<String> = node.tokens().map(|t| String::from_utf8_lossy(t.text()).into_owned()).collect();
    parts.join(" ")
}

fn kind_name(kind: tx0_syntax::SyntaxKind) -> &'static str {
    tx0_c::C.kind_name(kind)
}

fn binary_op(kind: tx0_syntax::SyntaxKind) -> Option<OpKind> {
    Some(match kind {
        k if k == PLUS => OpKind::Add,
        k if k == MINUS => OpKind::Sub,
        k if k == STAR => OpKind::Mul,
        k if k == SLASH => OpKind::Div,
        k if k == PERCENT => OpKind::Rem,
        k if k == AMP => OpKind::And,
        k if k == PIPE => OpKind::Or,
        k if k == CARET => OpKind::Xor,
        k if k == LT2 => OpKind::Shl,
        k if k == GT2 => OpKind::Shr,
        k if k == EQ2 => OpKind::Eq,
        k if k == NEQ => OpKind::Ne,
        k if k == LT => OpKind::Lt,
        k if k == LT_EQ => OpKind::Le,
        k if k == GT => OpKind::Gt,
        k if k == GT_EQ => OpKind::Ge,
        _ => return None,
    })
}

fn compound_op(kind: tx0_syntax::SyntaxKind) -> Option<OpKind> {
    Some(match kind {
        k if k == PLUS_EQ => OpKind::Add,
        k if k == MINUS_EQ => OpKind::Sub,
        k if k == STAR_EQ => OpKind::Mul,
        k if k == SLASH_EQ => OpKind::Div,
        k if k == PERCENT_EQ => OpKind::Rem,
        k if k == AMP_EQ => OpKind::And,
        k if k == PIPE_EQ => OpKind::Or,
        k if k == CARET_EQ => OpKind::Xor,
        k if k == LT2_EQ => OpKind::Shl,
        k if k == GT2_EQ => OpKind::Shr,
        _ => return None,
    })
}

/// How each local variable and parameter of a function is kept, by its declaration
/// node: those whose address is taken live in cells, arrays and structs are storage,
/// variables of types the file does not show live in cells, and the rest are values.
fn storage_of(scopes: &Scopes<'_>, def: SyntaxNode<'_>) -> HashMap<NodeId, Storage> {
    let mut out = HashMap::new();
    let mut addressed = HashSet::new();
    for name in def.descendants().filter(|n| n.kind() == NAME_REF) {
        let Target::Decl(decl) = scopes.resolve(name) else { continue };
        if !matches!(decl.kind, DeclKind::Local | DeclKind::Parameter | DeclKind::StaticLocal) {
            continue;
        }
        let mut up = name;
        while let Some(p) = up.parent().filter(|p| p.kind() == PAREN_EXPR) {
            up = p;
        }
        let cast_address = |p: SyntaxNode<'_>| {
            // `(T) &x` with a type the parser does not know reads as `(T) & x`.
            p.kind() == BINARY_EXPR
                && p.child_token(AMP).is_some()
                && p.children().last() == Some(up)
                && p.first_child()
                    .is_some_and(|l| l.kind() == PAREN_EXPR && l.children().all(|c| c.kind() == NAME_REF))
        };
        if up
            .parent()
            .is_some_and(|p| (p.kind() == PREFIX_EXPR && p.child_token(AMP).is_some()) || cast_address(p))
        {
            addressed.insert(decl.node.id());
        }
        out.entry(decl.node.id()).or_insert_with(|| {
            if decl.kind == DeclKind::StaticLocal {
                return Storage::Static;
            }
            match decl_type(scopes, &decl) {
                Some(ty) if ty.is_array() && decl.kind == DeclKind::Local => Storage::Object,
                Some(ty) if ty.derived.is_empty() && matches!(ty.base, Base::Record(_)) => {
                    if decl.kind == DeclKind::Local { Storage::Object } else { Storage::Value }
                }
                Some(ty) if ty.is_volatile() => Storage::Cell,
                Some(_) => Storage::Value,
                None if decl
                    .declarator
                    .and_then(crate::types::derivations)
                    .is_some_and(|d| matches!(d.first(), Some(crate::types::Derived::Pointer { .. }))) =>
                {
                    Storage::Value
                }
                None if decl.kind == DeclKind::Parameter => Storage::Value,
                None => Storage::Cell,
            }
        });
    }
    // A name that a macro use keeps from resolving may still be a local of the function.
    let names: HashMap<&[u8], NodeId> = def
        .descendants()
        .filter(|n| n.kind() == INIT_DECLARATOR || n.kind() == PARAM)
        .filter_map(|n| {
            let declarator = n.children().find(|c| DECLARATORS.contains(&c.kind()))?;
            Some((declarator_name(declarator)?.text(), n.id()))
        })
        .collect();
    for name in def.descendants().filter(|n| n.kind() == NAME_REF) {
        if !matches!(scopes.resolve(name), Target::Unknown) {
            continue;
        }
        let Some(&decl) = names.get(name.text()) else { continue };
        let mut up = name;
        while let Some(p) = up.parent().filter(|p| p.kind() == PAREN_EXPR) {
            up = p;
        }
        if up.parent().is_some_and(|p| p.kind() == PREFIX_EXPR && p.child_token(AMP).is_some()) {
            addressed.insert(decl);
        }
    }
    for decl in addressed {
        if let Some(storage) = out.get_mut(&decl)
            && *storage == Storage::Value
        {
            *storage = Storage::Cell;
        }
    }
    out
}

/// The functions that the tokens say do not return: declared with `_Noreturn`,
/// `[[noreturn]]`, `__attribute__((noreturn))` or a project's macro for them (see
/// `noreturn_marker`), or defined here with a body that has no `return` and ends in a call
/// of such a function. The name is the first identifier at the top level of the
/// declaration that a `(` follows, other than the keywords of attributes.
#[must_use]
pub fn noreturn_names<'t>(tokens: impl Iterator<Item = &'t [u8]>) -> Vec<Vec<u8>> {
    let tokens: Vec<&[u8]> = tokens.collect();
    let macros = macros_calling(&tokens);
    inferred(&tokens, &macros)
}

/// [`noreturn_names`] of a tree as written, whose directives are nodes of their own: the
/// declarations and bodies are read without them, and the macros from them.
#[must_use]
pub fn noreturn_names_of_tree(tree: &SyntaxTree) -> Vec<Vec<u8>> {
    // One pass over the nodes marks the tokens of the directives: all of a line directive,
    // and of a conditional only its own tokens, as it may hold the code of its branch.
    let root = tree.root();
    let all = root.token_ids();
    let mut skip = vec![false; (all.end - all.start) as usize];
    let mut macros = Vec::new();
    for node in root.descendants() {
        let kind = node.kind();
        if !crate::syntax::is_directive(kind) {
            continue;
        }
        if CONDITIONALS.contains(&kind) {
            for token in node.child_tokens() {
                skip[(token.id().0 - all.start) as usize] = true;
            }
            continue;
        }
        let own = node.token_ids();
        skip[(own.start - all.start) as usize..(own.end - all.start) as usize].fill(true);
        if let Some(define) = crate::directives::Define::of(node) {
            let body = define.body_tokens();
            if let (Some(callee), Some(open)) = (body.first(), body.get(1))
                && open.text() == b"("
            {
                macros.push((define.name.text(), callee.text()));
            }
        }
    }
    let tokens: Vec<&[u8]> =
        root.tokens().zip(&skip).filter(|&(_, &skipped)| !skipped).map(|(token, _)| token.text()).collect();
    inferred(&tokens, &macros)
}

/// The functions and macros that do not return, by declaration, by body, and by a macro
/// whose body starts with a call of one, given the macros as (name, first callee).
fn inferred(tokens: &[&[u8]], macros: &[(&[u8], &[u8])]) -> Vec<Vec<u8>> {
    let mut out = declared_noreturn(tokens);
    // A function defined here whose body has no `return` and ends in a call that does not
    // return does not return either, as `static void die(...) { ...; exit(1); }`, and so
    // does a macro whose body starts with such a call. Each round may find callers of the
    // functions the round before found.
    for _ in 0..4 {
        let mut found = ending_in_noreturn(tokens, &out);
        for &(name, callee) in macros {
            let ends = NORETURN.contains(&callee) || out.iter().any(|k| k == callee);
            if ends && !out.iter().any(|k| k == name) && !found.iter().any(|k| k == name) {
                found.push(name.to_vec());
            }
        }
        if found.is_empty() {
            break;
        }
        out.extend(found);
        out.sort();
    }
    out
}

/// Whether a token marks a declaration as not returning: the keywords and attributes of the
/// standard and of compilers, and the macros projects define for them, as `__dead`,
/// `NORETURN`, `G_NORETURN` or `pg_noreturn`.
fn noreturn_marker(token: &[u8]) -> bool {
    matches!(token, b"__dead" | b"__dead2")
        || token.windows(8).any(|w| w.eq_ignore_ascii_case(b"noreturn"))
        || token.windows(9).any(|w| w.eq_ignore_ascii_case(b"no_return"))
}

/// The functions defined among the tokens whose body contains no `return` and whose last
/// statement calls a function that does not return, or is an `if` with an `else` whose
/// branches all end so.
fn ending_in_noreturn(tokens: &[&[u8]], known: &[Vec<u8>]) -> Vec<Vec<u8>> {
    let ends = |name: &[u8]| NORETURN.contains(&name) || known.iter().any(|k| k == name);
    let mut out: Vec<Vec<u8>> = Vec::new();
    let mut parens = 0u32;
    let mut name: Option<&[u8]> = None;
    let mut i = 0;
    while i < tokens.len() {
        let token = tokens[i];
        match token {
            b"(" => {
                if parens == 0
                    && i > 0
                    && tokens[i - 1].first().is_some_and(|c| c.is_ascii_alphabetic() || *c == b'_')
                    && !tokens[i - 1].starts_with(b"__attribute")
                {
                    name.get_or_insert(tokens[i - 1]);
                }
                parens += 1;
            }
            b")" => parens = parens.saturating_sub(1),
            b";" if parens == 0 => name = None,
            b"{" if parens == 0 => {
                // A body: from here to the matching brace.
                let start = i + 1;
                let mut depth = 1u32;
                let mut j = start;
                while j < tokens.len() && depth > 0 {
                    match tokens[j] {
                        b"{" => depth += 1,
                        b"}" => depth -= 1,
                        _ => {}
                    }
                    j += 1;
                }
                let body = &tokens[start..j.saturating_sub(1).max(start)];
                if let Some(n) = name.take()
                    && !known.iter().any(|k| k == n)
                    && !out.iter().any(|o| o == n)
                    && !body.contains(&&b"return"[..])
                    && ends_in_noreturn(body, &ends, 0)
                {
                    out.push(n.to_vec());
                }
                i = j;
                continue;
            }
            _ => {}
        }
        i += 1;
    }
    out
}

/// The macros defined among the tokens, as `#define LUAI_THROW(L,c) longjmp((c)->b,1)` or
/// `#define DIE abort()`, with the function their body starts by calling.
fn macros_calling<'t>(tokens: &[&'t [u8]]) -> Vec<(&'t [u8], &'t [u8])> {
    let mut out = Vec::new();
    for (i, w) in tokens.windows(3).enumerate() {
        if w[0] != b"#" || w[1] != b"define" {
            continue;
        }
        // The body starts after the parameters of a function-like macro, if any.
        let mut body = i + 3;
        if tokens.get(body) == Some(&&b"("[..]) {
            let Some(close) = tokens[body..].iter().position(|t| *t == b")") else { continue };
            body += close + 1;
        }
        if let (Some(&callee), Some(&open)) = (tokens.get(body), tokens.get(body + 1))
            && open == b"("
        {
            out.push((w[2], callee));
        }
    }
    out
}

/// Whether the statements end in a call of a function that does not return: a plain call
/// as the last statement, or a last statement `if (..) { .. } else if (..) { .. } else
/// { .. }` whose blocks all end so, as `luaD_throw` does with `longjmp` and `exit`.
fn ends_in_noreturn(body: &[&[u8]], ends: &dyn std::ops::Fn(&[u8]) -> bool, depth: u32) -> bool {
    if last_call(body).is_some_and(ends) {
        return true;
    }
    if depth > 8 || body.last() != Some(&&b"}"[..]) {
        return false;
    }
    // The blocks of the chain, from the last one back, with the token before each.
    let mut end = body.len();
    let mut after_else = false;
    loop {
        let Some(open) = matching_open(body, end - 1, b"{", b"}") else { return false };
        if !ends_in_noreturn(&body[open + 1..end - 1], ends, depth + 1) {
            return false;
        }
        match open.checked_sub(1).map(|k| body[k]) {
            // `else { .. }`: the branch before it ends at its own closing brace.
            Some(b"else") if open >= 2 && body[open - 2] == b"}" => {
                after_else = true;
                end = open - 1;
            }
            // `if (..) { .. }`, alone or after `else`.
            Some(b")") => {
                let Some(paren) = matching_open(body, open - 1, b"(", b")") else { return false };
                if paren == 0 || body[paren - 1] != b"if" {
                    return false;
                }
                let k = paren - 1;
                if k >= 2 && body[k - 1] == b"else" && body[k - 2] == b"}" {
                    end = k - 1;
                } else {
                    // The first `if` of the chain must start a statement, and the chain must
                    // end in a plain `else`.
                    let whole = k == 0 || matches!(body[k - 1], b";" | b"{" | b"}" | b":");
                    return whole && after_else;
                }
            }
            _ => return false,
        }
    }
}

/// The index of the token that opens the bracket closed at `close`.
fn matching_open(tokens: &[&[u8]], close: usize, open: &[u8], shut: &[u8]) -> Option<usize> {
    let mut depth = 0u32;
    let mut k = close + 1;
    while k > 0 {
        k -= 1;
        if tokens[k] == shut {
            depth += 1;
        } else if tokens[k] == open {
            depth -= 1;
            if depth == 0 {
                return Some(k);
            }
        }
    }
    None
}

/// The function a body's last statement calls, if that statement is a plain call:
/// `name(...);` at the top level of the body.
fn last_call<'t>(body: &[&'t [u8]]) -> Option<&'t [u8]> {
    let (&last, rest) = body.split_last()?;
    if last != b";" {
        return None;
    }
    let (&close, rest) = rest.split_last()?;
    if close != b")" {
        return None;
    }
    let mut depth = 1u32;
    let mut k = rest.len();
    while k > 0 && depth > 0 {
        k -= 1;
        match rest[k] {
            b")" => depth += 1,
            b"(" => depth -= 1,
            _ => {}
        }
    }
    if depth != 0 || k == 0 {
        return None;
    }
    let callee = rest[k - 1];
    // The call must be the whole statement: what precedes it ends another statement.
    let before = if k >= 2 { Some(rest[k - 2]) } else { None };
    let whole = before.is_none_or(|b| matches!(b, b";" | b"{" | b"}" | b":"));
    (whole && callee.first().is_some_and(|c| c.is_ascii_alphabetic() || *c == b'_')).then_some(callee)
}

/// The functions that declarations among the tokens say do not return.
fn declared_noreturn(tokens: &[&[u8]]) -> Vec<Vec<u8>> {
    const NOT_NAMES: &[&[u8]] = &[
        b"__attribute__",
        b"__attribute",
        b"__declspec",
        b"typeof",
        b"__typeof__",
        b"__typeof",
        b"asm",
        b"__asm__",
        b"__asm",
        b"sizeof",
        b"alignas",
        b"_Alignas",
        b"__alignof__",
        b"_Static_assert",
        b"static_assert",
    ];
    let mut out: Vec<Vec<u8>> = Vec::new();
    let (mut parens, mut braces) = (0u32, 0u32);
    let mut marked = false;
    let mut name: Option<&[u8]> = None;
    let mut previous: Option<&[u8]> = None;
    let mut finish = |marked: &mut bool, name: &mut Option<&[u8]>| {
        if *marked
            && let Some(n) = name.take()
            && !noreturn_marker(n)
            && !out.iter().any(|o| o == n)
        {
            out.push(n.to_vec());
        }
        *marked = false;
        *name = None;
    };
    for &token in tokens {
        match token {
            b"(" => {
                if parens == 0
                    && braces == 0
                    && name.is_none()
                    && let Some(p) = previous
                    && p.first().is_some_and(|c| c.is_ascii_alphabetic() || *c == b'_')
                    && !NOT_NAMES.contains(&p)
                {
                    name = Some(p);
                }
                parens += 1;
            }
            b")" => parens = parens.saturating_sub(1),
            b"{" if parens == 0 => {
                if braces == 0 {
                    finish(&mut marked, &mut name);
                }
                braces += 1;
            }
            b"}" if parens == 0 => {
                braces = braces.saturating_sub(1);
                if braces == 0 {
                    marked = false;
                    name = None;
                }
            }
            b";" if parens == 0 && braces == 0 => finish(&mut marked, &mut name),
            _ if braces == 0 && noreturn_marker(token) => marked = true,
            _ => {}
        }
        previous = Some(token);
    }
    out.sort();
    out
}
