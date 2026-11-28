//! What the rules on data flow share: the bodies of a file lowered to the IR, the
//! analyses of each, computed when a rule first asks, and the way back from the IR to the
//! syntax.

use std::cell::OnceCell;
use std::rc::Rc;

use tx0_dataflow::{Constants, Limits, Nullnesses, constants, nullness};
use tx0_ir::{BlockId, Body, BodyFlags, EdgeKind, Inst, Span, ValueId};
use tx0_java::kind::{
    ASSIGN_EXPR, BLOCK, CATCH_CLAUSE, CLASS_BODY, CONSTRUCTOR_DECL, DECLARATOR, ENUM_BODY, EXPR_STMT,
    FINALLY_CLAUSE, LAMBDA_EXPR, LITERAL, LOCAL_VAR_DECL, METHOD_DECL, MINUS, MINUS2, NAME, PARAM,
    PAREN_EXPR, PLUS2, POSTFIX_EXPR, PREFIX_EXPR, RESOURCE_SPEC, TRY_STMT,
};
use tx0_rule::Context;
use tx0_syntax::{SyntaxNode, SyntaxToken, SyntaxTree};

use super::facts::local_var;
use crate::lower::Lowered;
use crate::scope::{Scopes, Variable};
use crate::syntax::{operation, unparen};

/// The most instruction evaluations the constant analysis spends on one body.
const CONSTANT_STEPS: u64 = 200_000;

/// The lowered bodies of a file and their analyses.
pub(crate) struct Flow {
    pub(crate) lowered: Rc<Lowered>,
    facts: Vec<Facts>,
}

/// The analyses of one body, each computed once.
#[derive(Default)]
pub(crate) struct Facts {
    constants: OnceCell<Constants>,
    nullness: OnceCell<Nullnesses>,
    live: OnceCell<Vec<bool>>,
    uses: OnceCell<Vec<u32>>,
}

impl Flow {
    pub(crate) fn of(cx: &Context<'_>) -> Rc<Self> {
        let lowered = Lowered::of(cx);
        cx.shared(|_| {
            let facts = lowered.bodies.iter().map(|_| Facts::default()).collect();
            Flow { lowered, facts }
        })
    }

    /// The bodies whose every construct the lowering understood, with their facts.
    pub(crate) fn bodies(&self) -> impl Iterator<Item = (&Body, &Facts)> + '_ {
        self.lowered
            .bodies
            .iter()
            .zip(&self.facts)
            .map(|(lowered, facts)| (&lowered.body, facts))
            .filter(|(body, _)| !body.flags.contains(BodyFlags::OPAQUE))
    }
}

impl Flow {
    /// As [`Flow::bodies`], with the syntax node each body comes from.
    pub(crate) fn bodies_with_nodes(&self) -> impl Iterator<Item = (tx0_syntax::NodeId, &Body, &Facts)> + '_ {
        self.lowered
            .bodies
            .iter()
            .zip(&self.facts)
            .map(|(lowered, facts)| (lowered.node, &lowered.body, facts))
            .filter(|(_, body, _)| !body.flags.contains(BodyFlags::OPAQUE))
    }
}

impl Facts {
    pub(crate) fn constants(&self, body: &Body) -> &Constants {
        self.constants.get_or_init(|| constants(body, CONSTANT_STEPS))
    }

    pub(crate) fn nullness(&self, body: &Body) -> &Nullnesses {
        self.nullness.get_or_init(|| nullness(body, Limits::default()))
    }

    /// Whether each value can make a difference: it is read by something with an effect,
    /// a call, a store, a load that may throw, an intrinsic or a terminator, or by an
    /// operation or block parameter whose own value can. A
    /// value that only feeds its own next version around a loop, as `count++` with
    /// nothing else reading `count`, does not.
    pub(crate) fn live(&self, body: &Body) -> &[bool] {
        self.live.get_or_init(|| live_values(body))
    }

    /// How often each value is read, counting edge arguments.
    pub(crate) fn uses(&self, body: &Body) -> &[u32] {
        self.uses.get_or_init(|| body.use_counts())
    }
}

fn live_values(body: &Body) -> Vec<bool> {
    let mut live = vec![false; body.values.len()];
    let mut work: Vec<ValueId> = Vec::new();
    let mark = |v: ValueId, live: &mut Vec<bool>, work: &mut Vec<ValueId>| {
        if !live[v.index()] {
            live[v.index()] = true;
            work.push(v);
        }
    };
    // Where each value is defined by an operation without effects, and which edge
    // arguments flow into each block parameter.
    let mut pure: Vec<Option<(BlockId, usize)>> = vec![None; body.values.len()];
    let mut incoming: Vec<Vec<ValueId>> = vec![Vec::new(); body.values.len()];
    for id in body.block_ids() {
        let block = body.block(id);
        for (i, inst) in body.insts_of(id).iter().enumerate() {
            match inst {
                Inst::Const { dst, .. }
                | Inst::Op { dst, .. }
                | Inst::Alloc { dst, .. }
                | Inst::MakeClosure { dst, .. } => {
                    pure[dst.index()] = Some((id, i));
                }
                _ => body.uses(inst, |v| mark(v, &mut live, &mut work)),
            }
        }
        body.term_uses(&block.term, |v| mark(v, &mut live, &mut work));
        for (edge, kind) in block.term.edges() {
            let params = body.params_of(edge.block);
            let offset = usize::from(kind == EdgeKind::Unwind);
            for (i, &arg) in body.list(edge.args).iter().enumerate() {
                if let Some(&param) = params.get(i + offset) {
                    incoming[param.index()].push(arg);
                }
            }
        }
    }
    while let Some(v) = work.pop() {
        if let Some((block, i)) = pure[v.index()] {
            body.uses(&body.insts_of(block)[i], |u| mark(u, &mut live, &mut work));
        }
        for &arg in &incoming[v.index()] {
            mark(arg, &mut live, &mut work);
        }
    }
    live
}

/// The node of the tree that a span of the IR stands for: the smallest node covering it.
pub(crate) fn node_at(tree: &SyntaxTree, span: Span) -> Option<SyntaxNode<'_>> {
    crate::lower::covering(tree, span)
}

/// Whether a node is in code that runs apart from the code around it: a lambda or a class
/// body, before the method around it is reached.
fn stops(node: SyntaxNode<'_>) -> bool {
    [LAMBDA_EXPR, CLASS_BODY, ENUM_BODY, METHOD_DECL, CONSTRUCTOR_DECL].contains(&node.kind())
}

/// The `try` statements around a node, in the same body, innermost first, with the part of
/// each that holds the node.
pub(crate) fn enclosing_tries(
    node: SyntaxNode<'_>,
) -> impl Iterator<Item = (SyntaxNode<'_>, SyntaxNode<'_>)> {
    let mut child = node;
    node.ancestors().take_while(|a| !stops(*a)).filter_map(move |a| {
        let part = child;
        child = a;
        (a.kind() == TRY_STMT).then_some((a, part))
    })
}

/// Whether a node is in the block of a `try` statement that catches an exception a failed
/// dereference throws: `NullPointerException` or one of its supertypes.
pub(crate) fn null_pointer_caught(node: SyntaxNode<'_>) -> bool {
    enclosing_tries(node).any(|(stmt, part)| {
        part.kind() == tx0_java::kind::BLOCK
            && stmt.children().filter(|c| c.kind() == CATCH_CLAUSE).any(|clause| {
                clause.child(PARAM).is_some_and(|p| {
                    p.tokens().any(|t| {
                        matches!(
                            t.text(),
                            b"NullPointerException" | b"RuntimeException" | b"Exception" | b"Throwable"
                        )
                    })
                })
            })
    })
}

/// How an assignment to a local variable is written.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Store {
    /// The initializer of a declaration.
    Declaration,
    /// `x = value`.
    Plain,
    /// `x += value` and the other compound operators.
    Compound,
    /// `x++`, `++x`, `x--` and `--x`.
    Step,
}

/// An assignment to a local variable, found from the expression whose value it stores.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Assignment<'a> {
    pub(crate) store: Store,
    /// The declarator, assignment or step expression.
    pub(crate) node: SyntaxNode<'a>,
    pub(crate) var: Variable<'a>,
}

/// The assignment to a local variable that stores the value of `value`, an expression or
/// a part of one: the nearest declaration, assignment or step around it, within its
/// statement.
pub(crate) fn assignment_of<'a>(scopes: &Scopes<'a>, value: SyntaxNode<'a>) -> Option<Assignment<'a>> {
    for node in std::iter::once(value).chain(value.ancestors()) {
        let kind = node.kind();
        if stops(node) || kind == EXPR_STMT || kind == BLOCK {
            return None;
        }
        if kind == DECLARATOR {
            node.parent().filter(|p| p.kind() == LOCAL_VAR_DECL)?;
            let name = node.child(NAME)?.first_token()?;
            let var = scopes.variables().find(|v| v.name == name)?;
            return Some(Assignment { store: Store::Declaration, node, var });
        }
        if kind == ASSIGN_EXPR {
            let op = operation(node)?;
            let store = if op.operator == "=" { Store::Plain } else { Store::Compound };
            let var = local_var(scopes, op.left)?;
            return Some(Assignment { store, node, var });
        }
        if (kind == PREFIX_EXPR || kind == POSTFIX_EXPR)
            && node.child_tokens().any(|t| t.kind() == PLUS2 || t.kind() == MINUS2)
        {
            let var = local_var(scopes, node.first_child()?)?;
            return Some(Assignment { store: Store::Step, node, var });
        }
    }
    None
}

/// Whether a reference to a variable reads its value for something other than updating
/// the variable itself: it is not the target of `=`, of a compound assignment or of `++`
/// and `--`.
pub(crate) fn reads_value(reference: SyntaxToken<'_>) -> bool {
    let mut up = reference.parent();
    while let Some(p) = up.parent().filter(|p| p.kind() == PAREN_EXPR) {
        up = p;
    }
    let Some(parent) = up.parent() else { return true };
    if parent.kind() == ASSIGN_EXPR {
        return parent.first_child() != Some(up);
    }
    if parent.kind() == PREFIX_EXPR || parent.kind() == POSTFIX_EXPR {
        return !parent.child_tokens().any(|t| t.kind() == PLUS2 || t.kind() == MINUS2);
    }
    true
}

/// Whether a node is in the block or resources of a `try` statement with a handler or a
/// `finally` block, while the variable is declared outside that statement: an exception
/// that does not come from a call, such as a failed cast, may then carry the variable's
/// value to code the IR does not connect.
pub(crate) fn guarded_outside(node: SyntaxNode<'_>, var: &Variable<'_>) -> bool {
    enclosing_tries(node).any(|(stmt, part)| {
        (part.kind() == BLOCK || part.kind() == RESOURCE_SPEC)
            && (stmt.child(CATCH_CLAUSE).is_some() || stmt.child(FINALLY_CLAUSE).is_some())
            && !(stmt.text_range().start <= var.node.text_range().start
                && var.node.text_range().end <= stmt.text_range().end)
    })
}

/// Whether a variable's name says its value is dropped on purpose.
pub(crate) fn named_unused(name: &[u8]) -> bool {
    name == b"_"
        || name.starts_with(b"ignore")
        || name.starts_with(b"unused")
        || name.starts_with(b"dummy")
        || name.starts_with(b"discard")
}

/// The condition a branch of the IR tests, when it is one written in the source: the
/// condition of an `if`, a loop or a conditional expression, a `when` guard, or an operand
/// of `&&`, `||` or `!` in one of these. Branches the lowering adds,
/// for the cases of a `switch`, the type tests of `instanceof` and patterns, `assert` and
/// the checks of assertion libraries, give `None`, and so do literals.
pub(crate) fn condition_at(tree: &SyntaxTree, span: Span) -> Option<SyntaxNode<'_>> {
    use tx0_java::kind::{
        BINARY_EXPR, CONDITIONAL_EXPR, DO_STMT, FOR_STMT, GUARD, IF_STMT, INSTANCEOF_EXPR, METHOD_CALL,
        WHILE_STMT,
    };
    let node = node_at(tree, span)?;
    if node.text_range().start != span.start || node.text_range().end != span.end {
        return None;
    }
    if [LITERAL, INSTANCEOF_EXPR, METHOD_CALL].contains(&node.kind()) {
        return None;
    }
    let mut up = node;
    loop {
        let parent = up.parent()?;
        let kind = parent.kind();
        let logical = kind == BINARY_EXPR
            && operation(parent).is_some_and(|o| o.operator == "&&" || o.operator == "||");
        if kind == PAREN_EXPR || logical || crate::syntax::negates(parent) {
            up = parent;
            continue;
        }
        let first = parent.first_child() == Some(up);
        let fits = match kind {
            k if k == IF_STMT || k == WHILE_STMT || k == CONDITIONAL_EXPR => first,
            k if k == DO_STMT => parent.children().nth(1) == Some(up),
            k if k == FOR_STMT || k == GUARD => true,
            _ => false,
        };
        return fits.then_some(node);
    }
}

/// Whether an expression reads a local variable or parameter, whose value the analyses
/// follow.
pub(crate) fn reads_local(scopes: &Scopes<'_>, expr: SyntaxNode<'_>) -> bool {
    use tx0_java::kind::NAME_REF;
    std::iter::once(expr)
        .chain(expr.descendants())
        .filter(|n| n.kind() == NAME_REF)
        .any(|n| local_var(scopes, n).is_some())
}

/// Whether an expression is a literal, possibly negated: a value written down rather than
/// computed.
pub(crate) fn is_literal(expr: SyntaxNode<'_>) -> bool {
    let expr = unparen(expr);
    expr.kind() == LITERAL
        || (expr.kind() == PREFIX_EXPR
            && expr.child_token(MINUS).is_some()
            && expr.first_child().is_some_and(|e| unparen(e).kind() == LITERAL))
}
