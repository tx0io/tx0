use tx0_config::{Level, RuleInfo, Tier};
use tx0_dataflow::needed_values;
use tx0_go::kind::{
    ASSIGN_STMT, BLOCK, CALL_EXPR, CASE_CLAUSE, COMM_CLAUSE, DEFER_STMT, EXPR_LIST, IDENT, IF_STMT, NAME,
    PARAM_DECL, RESULT, RETURN_STMT, SHORT_VAR_DECL, VAR_DECL, VAR_SPEC,
};
use tx0_ir::{BodyFlags, Def, Inst};
use tx0_rule::{Context, Rule};
use tx0_syntax::{SyntaxNode, TokenId};

use super::info;
use crate::lower::{Lowering, functions, local};
use crate::scope::Scopes;
use crate::syntax::{If, error_like, unparen};

/// ```go
/// data, err := read(path)
/// data, err = decode(data)
/// if err != nil {
/// ```
/// The error of `read` is assigned to `err` and replaced by the next assignment before any
/// check, so a failed read goes unnoticed and `decode` works on bad data. The compiler
/// accepts this because `err` is read later; only the first value is lost.
///
/// The rule follows each function through the shared IR, where every assignment makes a new
/// value, and asks the dataflow analysis which values are never needed on any path. A
/// value is reported when it is the result of a call, it is assigned to a variable whose
/// name marks it as an error (`err`, or ending in `err` or `Err`), and nothing reads it
/// before it is overwritten or the function returns. Functions with constructs the lowering
/// does not understand are skipped, and so are variables that the function explicitly
/// discards with `_ = err`.
pub(crate) struct UnreadError(RuleInfo);

impl UnreadError {
    pub(crate) fn new() -> Self {
        Self(info(
            "unread-error",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "an error returned by a call is stored in a variable and overwritten or dropped before anything reads it",
        ))
    }
}

impl Default for UnreadError {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for UnreadError {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        let lowering = Lowering::of(cx);
        let tree = cx.tree();
        let mut found = Vec::new();
        let candidates = functions(tree).filter(|&f| may_leave_error_unread(&scopes, f));
        let bodies: Vec<_> = candidates.map(|f| lowering.function(&scopes, f)).collect();
        for lowered in bodies.iter().flat_map(|b| b.iter()) {
            let body = &lowered.body;
            if body.flags.contains(BodyFlags::OPAQUE) {
                continue;
            }
            let mut needed: Option<Vec<bool>> = None;
            for (index, value) in body.values.iter().enumerate() {
                let Some(name) = value.name.map(|s| body.symbol(s)) else { continue };
                let from_call = matches!(value.def, Def::CallResult { .. })
                    || matches!(
                        body.def_inst(tx0_ir::ValueId(u32::try_from(index).unwrap_or(u32::MAX))),
                        Some(Inst::Call(_))
                    );
                if !from_call || !error_like(name.as_bytes()) {
                    continue;
                }
                let needed = needed.get_or_insert_with(|| needed_values(body));
                if needed[index] {
                    continue;
                }
                let function = tree.node(lowered.node);
                if discards(function, name.as_bytes()) {
                    continue;
                }
                let Some(node) = covering(tree.root(), value.span.start, value.span.end) else { continue };
                found.push((node, name.to_owned()));
            }
        }
        found.sort_by_key(|(n, _)| n.text_range().start);
        found.dedup_by_key(|(n, _)| n.id());
        for (node, name) in found {
            cx.report(node, format!("the error stored in `{name}` here is never read"))
                .note(
                    "it is overwritten or dropped before any check; check it, or assign it to `_` on purpose",
                )
                .emit();
        }
    }
}

/// Whether a function, with the literals inside it, may store the error of a call in a
/// variable that nothing reads, decided from its syntax before it is lowered.
///
/// In the IR, a value that any instruction reads is needed, whatever happens after. The
/// value a call assigns to a local variable is read when the next statement reads the
/// variable before anything else can assign it: as the condition of an `if` without an
/// init statement, or of the `if` whose init statement is the assignment, or in a `return`.
/// Any other assignment of a call to a variable named like an error may leave it unread,
/// and so may a function with deferred calls and named results, whose returns assign the
/// results.
pub(crate) fn may_leave_error_unread(scopes: &Scopes<'_>, function: SyntaxNode<'_>) -> bool {
    let (mut defers, mut named_error) = (false, false);
    for node in function.descendants() {
        let kind = node.kind();
        if kind == DEFER_STMT {
            defers = true;
        } else if kind == RESULT {
            named_error |= node
                .children()
                .filter(|n| n.kind() == PARAM_DECL)
                .any(|decl| decl.child_tokens().any(|t| t.kind() == IDENT && error_like(t.text())));
        } else if kind == ASSIGN_STMT || kind == SHORT_VAR_DECL {
            let mut lists = node.children().filter(|n| n.kind() == EXPR_LIST);
            let (Some(targets), Some(sources)) = (lists.next(), lists.next()) else { continue };
            if !sources.children().any(|s| unparen(s).kind() == CALL_EXPR) {
                continue;
            }
            for target in targets.children() {
                let target = unparen(target);
                if target.kind() != NAME || !error_like(target.text()) {
                    continue;
                }
                // Anything but a local is stored, which reads the value.
                if let Some(var) = local(scopes, target)
                    && !read_next(scopes, node, var)
                {
                    return true;
                }
            }
        } else if kind == VAR_SPEC {
            let Some(sources) = node.child(EXPR_LIST) else { continue };
            if !sources.children().any(|s| unparen(s).kind() == CALL_EXPR) {
                continue;
            }
            let decl = node.parent().filter(|d| {
                d.kind() == VAR_DECL && d.children().filter(|s| s.kind() == VAR_SPEC).count() == 1
            });
            for name in node.child_tokens().filter(|t| t.kind() == IDENT && error_like(t.text())) {
                if !decl.is_some_and(|decl| read_next(scopes, decl, name.id())) {
                    return true;
                }
            }
        }
    }
    defers && named_error
}

/// Whether the statement that follows `stmt` reads the variable before anything else.
fn read_next(scopes: &Scopes<'_>, stmt: SyntaxNode<'_>, var: TokenId) -> bool {
    let reads =
        |node: SyntaxNode<'_>| node.descendants().any(|n| n.kind() == NAME && local(scopes, n) == Some(var));
    let Some(parent) = stmt.parent() else { return false };
    if parent.kind() == IF_STMT {
        return If::of(parent).is_some_and(|parts| parts.init == Some(stmt) && reads(parts.condition));
    }
    if ![BLOCK, CASE_CLAUSE, COMM_CLAUSE].contains(&parent.kind()) {
        return false;
    }
    let Some(next) = stmt.next_sibling() else { return false };
    match next.kind() {
        k if k == IF_STMT => If::of(next).is_some_and(|parts| parts.init.is_none() && reads(parts.condition)),
        k if k == RETURN_STMT => reads(next),
        _ => false,
    }
}

/// Whether a function says `_ = name` somewhere, discarding the variable on purpose.
fn discards(function: SyntaxNode<'_>, name: &[u8]) -> bool {
    function.descendants().filter(|n| n.kind() == ASSIGN_STMT).any(|assign| {
        let lists: Vec<_> = assign.children().filter(|n| n.kind() == EXPR_LIST).collect();
        let [targets, values] = lists.as_slice() else { return false };
        targets
            .children()
            .zip(values.children())
            .any(|(t, v)| t.text() == b"_" && v.kind() == NAME && v.text() == name)
    })
}

/// The smallest node that contains the byte range.
fn covering(root: SyntaxNode<'_>, start: u32, end: u32) -> Option<SyntaxNode<'_>> {
    let mut node = root;
    if !(node.text_range().start <= start && end <= node.text_range().end) {
        return None;
    }
    while let Some(child) =
        node.children().find(|c| c.text_range().start <= start && end <= c.text_range().end)
    {
        node = child;
    }
    Some(node)
}
