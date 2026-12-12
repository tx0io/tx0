use tx0_config::{Level, RuleInfo, Tier};
use tx0_go::kind::{
    ARG_LIST, ASSIGN_STMT, CALL_EXPR, COMPOSITE_LIT, EXPR_LIST, IDENT, INC_DEC_STMT, KEYED_ELEMENT,
    LITERAL_VALUE, NAME, SHORT_VAR_DECL, VAR_SPEC,
};
use tx0_ir::{BodyFlags, Constant, Def, Inst, ValueId};
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::lower::Lowering;
use crate::syntax::{covering_range, error_like};

/// ```go
/// n := len(items)
/// n = 0
/// for _, item := range items {
/// ```
/// A value is assigned to a variable and replaced, or the function ends, before anything
/// reads it. The compiler accepts this as long as the variable is read somewhere, but the
/// assignment does nothing: either it is left over, or a later read was meant to see it
/// and reads something else.
///
/// The rule follows each function through the shared IR, where every assignment makes a
/// new value, and asks the dataflow analysis which values are never needed on any path.
/// Reported is an assignment, declaration with a value, or increment of a local variable
/// whose value is not needed. Left alone are zero values such as `0`, `""`, `false`,
/// `nil` and `T{}`, which are often written to make the initial state explicit,
/// variables named like errors, which `unread-error` covers, variables that a function
/// literal captures and assigns, which live in memory rather than in values, variables
/// whose name is also written as a key of a composite literal, which may be a map key
/// that reads them, variables the function discards with `_ = x`, results of `append`,
/// which may be called for its writes into the array, variables given to `new` (since Go
/// 1.26, `new(v)` makes a pointer to a copy of the value `v`), and functions with constructs the
/// lowering does not understand.
pub(crate) struct DeadStore(RuleInfo);

impl DeadStore {
    pub(crate) fn new() -> Self {
        Self(info(
            "dead-store",
            Tier::Recommended,
            Level::Warning,
            &["bug", "maintainability"],
            "a value is assigned to a local variable and replaced or dropped before anything reads it",
        ))
    }
}

impl Default for DeadStore {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for DeadStore {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let lowered = Lowering::all(cx);
        let root = cx.tree().root();
        let mut found = Vec::new();
        for lowered in lowered.iter().flat_map(|f| f.iter()) {
            let body = &lowered.body;
            if body.flags.contains(BodyFlags::OPAQUE) {
                continue;
            }
            // Names the function uses on purpose or as keys, gathered once for all its values.
            let mut kept: Option<std::collections::HashSet<&[u8]>> = None;
            for (index, value) in body.values.iter().enumerate() {
                let Some(name) = value.name.map(|s| body.symbol(s)) else { continue };
                if matches!(value.def, Def::Param { .. }) || error_like(name.as_bytes()) || name == "_" {
                    continue;
                }
                let id = ValueId(u32::try_from(index).unwrap_or(u32::MAX));
                if let Some(Inst::Const { value: constant, .. }) = body.def_inst(id) {
                    let zero = matches!(
                        constant,
                        Constant::Null
                            | Constant::Zero
                            | Constant::Undef
                            | Constant::Bool(false)
                            | Constant::Int(0)
                    ) || matches!(constant, Constant::Str(s) if s.is_empty())
                        || matches!(constant, Constant::Number(n) if n.trim_matches(|c| c == '0' || c == '.').is_empty());
                    if zero {
                        continue;
                    }
                }
                let needed = lowered.needed();
                if needed[index] {
                    continue;
                }
                let node = covering_range(root, value.span.start, value.span.end);
                if zero_value(body, id, node) {
                    continue;
                }
                let Some(target) = assigned(node, name.as_bytes()) else { continue };
                // A name before `:` in a composite literal is a field to the lowering, which
                // cannot tell it from a map key that reads the variable.
                let function = cx.tree().node(lowered.node);
                let kept = kept.get_or_insert_with(|| {
                    let mut kept: std::collections::HashSet<&[u8]> =
                        literal_keys(function).into_iter().collect();
                    kept.extend(discarded(function));
                    kept.extend(new_operands(function));
                    kept
                });
                if kept.contains(&name.as_bytes()) {
                    continue;
                }
                found.push((target, name.to_owned()));
            }
        }
        found.sort_by_key(|(n, _)| n.text_range().start);
        found.dedup_by_key(|(n, _)| n.id());
        for (node, name) in found {
            cx.report(node, format!("the value assigned to `{name}` here is never read"))
                .note("it is replaced or the function ends before any read; remove the assignment or use the value")
                .emit();
        }
    }
}

/// Whether a value is a zero value written as such: a predeclared `nil` or `false` that
/// the lowering reads as a package variable because an import could provide it, or an
/// empty composite literal such as `T{}`.
fn zero_value(body: &tx0_ir::Body, value: ValueId, node: SyntaxNode<'_>) -> bool {
    match body.def_inst(value) {
        Some(Inst::Load { place, .. }) => {
            if let tx0_ir::Place::Global(sym) = body.place(*place) {
                return matches!(body.symbol(*sym).rsplit('.').next(), Some("nil" | "false"));
            }
        }
        // `s = append(s[:0], ...)` writes into the array of `s`, which may be the point.
        Some(Inst::Intrinsic { name, .. }) if body.symbol(*name) == "go.append" => return true,
        _ => {}
    }
    node.kind() == COMPOSITE_LIT && node.child(LITERAL_VALUE).is_some_and(|v| v.children().next().is_none())
}

/// The names a function uses on purpose by saying `_ = name`, or `_, _ = name, other`.
fn discarded(function: SyntaxNode<'_>) -> Vec<&[u8]> {
    let mut names = Vec::new();
    for assign in function.descendants().filter(|n| n.kind() == ASSIGN_STMT) {
        let lists: Vec<_> = assign.children().filter(|n| n.kind() == EXPR_LIST).collect();
        let [targets, values] = lists.as_slice() else { continue };
        for (t, v) in targets.children().zip(values.children()) {
            if t.text() == b"_" && v.kind() == NAME {
                names.push(v.text());
            }
        }
    }
    names
}

/// The names given to `new` in a function, as `v` in `new(v)`, which Go 1.26 reads as a
/// value. The lowering takes the operand of `new` for a type.
fn new_operands(function: SyntaxNode<'_>) -> Vec<&[u8]> {
    function
        .descendants()
        .filter(|n| {
            n.kind() == CALL_EXPR && n.first_child().is_some_and(|c| c.kind() == NAME && c.text() == b"new")
        })
        .filter_map(|call| {
            call.child(ARG_LIST)?.first_child().filter(|a| a.kind() == NAME).map(SyntaxNode::text)
        })
        .collect()
}

/// The names written as keys of composite literals in a function, as `name` in
/// `T{name: v}`.
fn literal_keys(function: SyntaxNode<'_>) -> Vec<&[u8]> {
    function
        .descendants()
        .filter(|n| n.kind() == KEYED_ELEMENT)
        .filter_map(|k| k.first_child().filter(|key| key.kind() == NAME).map(SyntaxNode::text))
        .collect()
}

/// The target `name` of the assignment, declaration or increment that a value comes from,
/// found from the expression of the value.
fn assigned<'a>(node: SyntaxNode<'a>, name: &[u8]) -> Option<SyntaxNode<'a>> {
    for ancestor in std::iter::once(node).chain(node.ancestors()) {
        let kind = ancestor.kind();
        if kind == INC_DEC_STMT {
            return ancestor.first_child().filter(|t| t.kind() == NAME && t.text() == name);
        }
        if kind == ASSIGN_STMT || kind == SHORT_VAR_DECL {
            let targets = ancestor.first_child().filter(|l| l.kind() == EXPR_LIST)?;
            // The value must come from the right-hand side, not from the targets.
            if crate::syntax::inside(node, targets) {
                return None;
            }
            return targets.children().find(|t| t.kind() == NAME && t.text() == name);
        }
        if kind == VAR_SPEC {
            return ancestor
                .child_tokens()
                .any(|t| t.kind() == IDENT && t.text() == name)
                .then_some(ancestor);
        }
        if [tx0_go::kind::BLOCK, tx0_go::kind::FUNC_LIT, tx0_go::kind::IF_STMT, tx0_go::kind::FOR_STMT]
            .contains(&kind)
        {
            return None;
        }
    }
    None
}
