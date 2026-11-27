use tx0_config::{Level, RuleInfo, Tier};
use tx0_dataflow::needed_values;
use tx0_go::kind::{ASSIGN_STMT, EXPR_LIST, NAME};
use tx0_ir::{BodyFlags, Def, Inst};
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::lower::Lowered;
use crate::syntax::error_like;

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
        let lowered = Lowered::of(cx);
        let tree = cx.tree();
        let mut found = Vec::new();
        for lowered in &lowered.bodies {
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
