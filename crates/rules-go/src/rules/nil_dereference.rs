use tx0_config::{Level, RuleInfo, Tier};
use tx0_dataflow::{Limits, may_dereference_null, nullness};
use tx0_go::kind::{
    ASSIGN_STMT, BANG_EQ, BINARY_EXPR, CALL_EXPR, CASE_CLAUSE, DEFER_STMT, EQ_EQ, EXPR_LIST, EXPR_STMT,
    IDENT, INDEX_EXPR, NAME, PARAM_DECL, PAREN_EXPR, RESULT, SELECTOR_EXPR, SHORT_VAR_DECL, STAR,
    SWITCH_STMT, TYPE_ASSERT_EXPR, TYPE_LIST, TYPE_SWITCH_STMT, UNARY_EXPR, VAR_SPEC,
};
use tx0_ir::{Body, BodyFlags, Constant, Inst, Place};
use tx0_rule::{Context, Rule};
use tx0_syntax::{SyntaxNode, SyntaxToken, TokenId};

use super::info;
use crate::lower::{LoweredBody, Lowering, functions, local};
use crate::scope::Scopes;
use crate::syntax::{operator, unparen};

/// A pointer, map or slice that is nil on every path to a use that panics on nil: a field
/// read or written through a nil pointer, `*p`, or an element written into a nil map or
/// slice.
///
/// ```go
/// var counts map[string]int
/// for _, w := range words {
///     counts[w]++ // panics: counts was never made
/// }
/// ```
///
/// The rule follows each function through the shared IR with the nullness analysis,
/// keeping apart up to four paths, so a variable assigned on some paths and checked
/// before use on the others is not reported. A value is nil only by a `nil` literal, by
/// the zero value of a type written as a pointer, map, slice, channel, function or
/// interface, or because the path took a comparison with nil. Variables whose address is
/// taken, or that a function literal assigns, may change behind the analysis' back and
/// are never nil to it. Functions with constructs the lowering does not understand are
/// skipped, and so are paths where the analysis gives up. So are functions that defer
/// something named like `recover`: a panic there is usually the point, as in tests of
/// recovery.
pub(crate) struct NilDereference(RuleInfo);

impl NilDereference {
    pub(crate) fn new() -> Self {
        Self(info(
            "nil-dereference",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "a nil pointer, map or slice is used in a way that panics",
        ))
    }
}

impl Default for NilDereference {
    fn default() -> Self {
        Self::new()
    }
}

/// Whether a body has a null constant at all; without one nothing can be nil.
fn has_null(body: &Body) -> bool {
    body.insts.iter().any(|i| matches!(i, Inst::Const { value: Constant::Null, .. }))
}

impl Rule for NilDereference {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        let lowering = Lowering::of(cx);
        let tree = cx.tree();
        for function in functions(tree).filter(|&f| may_dereference_nil(&scopes, f)) {
            for lowered in lowering.function(&scopes, function).iter() {
                check_body(cx, lowered);
            }
        }
    }
}

/// Reports the dereferences of a body that are nil on every path.
fn check_body(cx: &mut Context<'_>, lowered: &LoweredBody) {
    let tree = cx.tree();
    let body = &lowered.body;
    if body.flags.contains(BodyFlags::OPAQUE)
        || !has_null(body)
        || !may_dereference_null(body)
        || recovers(tree.node(lowered.node))
    {
        return;
    }
    let facts = nullness(body, Limits::default());
    for deref in facts.derefs.iter().filter(|d| d.always) {
        let span = body.spans_of(deref.block)[deref.inst];
        let Some(node) = covering(tree.root(), span.start, span.end) else { continue };
        let name = body.value(deref.value).name.map(|s| body.symbol(s).to_owned());
        let subject = name.map_or_else(|| "this value".to_owned(), |n| format!("`{n}`"));
        let message = match &body.insts_of(deref.block)[deref.inst] {
            Inst::Store { place, .. }
                if matches!(body.place(*place), Place::Index { .. } | Place::Dynamic { .. }) =>
            {
                format!("{subject} is nil here, so assigning an element to it panics")
            }
            _ => format!("{subject} is nil here, so dereferencing it panics"),
        };
        cx.report(node, message).note("it is nil on every path that reaches this point").emit();
    }
}

/// Whether a function, with the literals inside it, may dereference a local variable that
/// can be nil, decided from its syntax before it is lowered.
///
/// In the IR, a value is nil on some path only if it is a `nil` constant, a value compared
/// with one that may be nil, or a block parameter that receives one. Values move between
/// variables only by plain assignments, which give the target the value of the source.
/// So variables are grouped by assignments `a = b` and comparisons `a == b` between them,
/// and a group may be nil if it is assigned or compared with `nil`, is declared by `var`
/// without a value, is a named result, or is the operand or symbol of a type switch with
/// a `nil` case. A dereference is the operand of a field selection that is not called,
/// of `*`, or of an index expression. Without a dereference of a variable of such a
/// group, the analysis finds nothing to report.
pub(crate) fn may_dereference_nil(scopes: &Scopes<'_>, function: SyntaxNode<'_>) -> bool {
    let is_nil = |expr: SyntaxNode<'_>| {
        let expr = unparen(expr);
        expr.kind() == NAME && expr.text() == b"nil"
    };
    let mut links: Vec<(TokenId, TokenId)> = Vec::new();
    let mut seeds: Vec<TokenId> = Vec::new();
    let mut bases: Vec<TokenId> = Vec::new();
    let pair = |a: SyntaxNode<'_>, b: SyntaxNode<'_>, links: &mut Vec<_>, seeds: &mut Vec<_>| match (
        local(scopes, a),
        local(scopes, b),
    ) {
        (Some(a), Some(b)) => links.push((a, b)),
        (Some(a), None) if is_nil(b) => seeds.push(a),
        (None, Some(b)) if is_nil(a) => seeds.push(b),
        _ => {}
    };
    for node in function.descendants() {
        let kind = node.kind();
        if kind == BINARY_EXPR && matches!(operator(node), Some(k) if k == EQ_EQ || k == BANG_EQ) {
            let mut operands = node.children();
            if let (Some(a), Some(b)) = (operands.next(), operands.next()) {
                pair(a, b, &mut links, &mut seeds);
            }
        } else if kind == ASSIGN_STMT || kind == SHORT_VAR_DECL {
            let mut lists = node.children().filter(|n| n.kind() == EXPR_LIST);
            if let (Some(targets), Some(sources)) = (lists.next(), lists.next()) {
                for (a, b) in targets.children().zip(sources.children()) {
                    pair(a, b, &mut links, &mut seeds);
                }
            }
        } else if kind == VAR_SPEC {
            let names = node.child_tokens().filter(|t| t.kind() == IDENT).map(SyntaxToken::id);
            match node.child(EXPR_LIST) {
                None => seeds.extend(names),
                Some(sources) => {
                    for (name, source) in names.zip(sources.children()) {
                        if is_nil(source) {
                            seeds.push(name);
                        } else if let Some(source) = local(scopes, source) {
                            links.push((name, source));
                        }
                    }
                }
            }
        } else if kind == RESULT {
            for decl in node.children().filter(|n| n.kind() == PARAM_DECL) {
                seeds.extend(decl.child_tokens().filter(|t| t.kind() == IDENT).map(SyntaxToken::id));
            }
        } else if kind == SWITCH_STMT {
            let Some(tag) = switch_tag(node) else { continue };
            for clause in node.children().filter(|n| n.kind() == CASE_CLAUSE) {
                for case in clause.child(EXPR_LIST).into_iter().flat_map(SyntaxNode::children) {
                    pair(tag, case, &mut links, &mut seeds);
                }
            }
        } else if kind == TYPE_SWITCH_STMT {
            type_switch(scopes, node, &mut links, &mut seeds);
        } else if kind == SELECTOR_EXPR && !is_callee(node)
            || kind == INDEX_EXPR
            || kind == UNARY_EXPR && node.child_token(STAR).is_some()
        {
            let Some(base) = node.first_child() else { continue };
            if is_nil(base) {
                return true;
            }
            bases.extend(local(scopes, base));
        }
    }
    if bases.is_empty() || seeds.is_empty() {
        return false;
    }
    // Groups by union-find over the variables involved, numbered in sorted order.
    let mut vars: Vec<TokenId> =
        links.iter().flat_map(|&(a, b)| [a, b]).chain(seeds.iter().copied()).collect();
    vars.sort_unstable();
    vars.dedup();
    let index = |t: TokenId| vars.binary_search(&t).ok();
    let mut parent: Vec<usize> = (0..vars.len()).collect();
    let find = |parent: &mut Vec<usize>, mut i: usize| {
        while parent[i] != i {
            parent[i] = parent[parent[i]];
            i = parent[i];
        }
        i
    };
    for &(a, b) in &links {
        if let (Some(a), Some(b)) = (index(a), index(b)) {
            let (a, b) = (find(&mut parent, a), find(&mut parent, b));
            parent[a] = b;
        }
    }
    let mut nil = vec![false; vars.len()];
    for &seed in &seeds {
        if let Some(i) = index(seed) {
            let root = find(&mut parent, i);
            nil[root] = true;
        }
    }
    bases.iter().any(|&base| index(base).is_some_and(|i| nil[find(&mut parent, i)]))
}

/// The tag of an expression switch, the expression after its init statement.
fn switch_tag(stmt: SyntaxNode<'_>) -> Option<SyntaxNode<'_>> {
    let tag = stmt.children().take_while(|n| n.kind() != CASE_CLAUSE).last()?;
    let tag = if tag.kind() == EXPR_STMT { tag.first_child()? } else { tag };
    // A switch with only an init statement, `switch x := f(); {`, has no tag; its init
    // is no comparison, and pairing it compares nothing.
    Some(tag)
}

/// The groups that a type switch adds: its symbol holds the operand, and both may be nil
/// in a `nil` case.
fn type_switch(
    scopes: &Scopes<'_>,
    stmt: SyntaxNode<'_>,
    links: &mut Vec<(TokenId, TokenId)>,
    seeds: &mut Vec<TokenId>,
) {
    let guard = stmt.children().take_while(|n| n.kind() != CASE_CLAUSE).last();
    let Some(guard) = guard else { return };
    let mut symbol = None;
    let assertion = if guard.kind() == SHORT_VAR_DECL {
        let mut lists = guard.children().filter(|n| n.kind() == EXPR_LIST);
        symbol = lists
            .next()
            .and_then(SyntaxNode::first_child)
            .and_then(|s| local(scopes, s).or_else(|| s.first_token().map(SyntaxToken::id)));
        lists.next().and_then(SyntaxNode::first_child)
    } else {
        guard.first_child()
    };
    let operand = assertion
        .map(unparen)
        .filter(|a| a.kind() == TYPE_ASSERT_EXPR)
        .and_then(SyntaxNode::first_child)
        .and_then(|o| local(scopes, o));
    let nil_case = stmt.children().filter(|n| n.kind() == CASE_CLAUSE).any(|clause| {
        clause.child(TYPE_LIST).is_some_and(|l| l.tokens().any(|t| t.kind() == IDENT && t.text() == b"nil"))
    });
    if let (Some(symbol), Some(operand)) = (symbol, operand) {
        links.push((symbol, operand));
    }
    if nil_case {
        seeds.extend(symbol);
        seeds.extend(operand);
    }
}

/// Whether a selector is the function of a call, `x.M()`, which the lowering makes a
/// method call on `x` rather than a field read.
fn is_callee(selector: SyntaxNode<'_>) -> bool {
    let mut up = selector;
    while let Some(parent) = up.parent().filter(|p| p.kind() == PAREN_EXPR) {
        up = parent;
    }
    up.parent().is_some_and(|p| p.kind() == CALL_EXPR && p.first_child() == Some(up))
}

/// Whether a function defers something that looks like it recovers from panics, which
/// makes a panic in it look intended, as in tests of recovery.
fn recovers(function: SyntaxNode<'_>) -> bool {
    function.descendants().filter(|n| n.kind() == DEFER_STMT).any(|d| {
        d.tokens()
            .any(|t| t.kind() == IDENT && t.text().to_ascii_lowercase().windows(7).any(|w| w == b"recover"))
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
