use tx0_config::{Level, RuleInfo, Tier};
use tx0_dataflow::{Limits, nullness};
use tx0_go::kind::{DEFER_STMT, IDENT};
use tx0_ir::{Body, BodyFlags, Constant, Inst, Place};
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::lower::Lowered;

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
    body.blocks.iter().flat_map(|b| &b.insts).any(|i| matches!(i, Inst::Const { value: Constant::Null, .. }))
}

impl Rule for NilDereference {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let lowered = Lowered::of(cx);
        let tree = cx.tree();
        for lowered in &lowered.bodies {
            let body = &lowered.body;
            if body.flags.contains(BodyFlags::OPAQUE) || !has_null(body) || recovers(tree.node(lowered.node))
            {
                continue;
            }
            let facts = nullness(body, Limits::default());
            for deref in facts.derefs.iter().filter(|d| d.always) {
                let span = body.block(deref.block).spans[deref.inst];
                let Some(node) = covering(tree.root(), span.start, span.end) else { continue };
                let name = body.value(deref.value).name.map(|s| body.symbol(s).to_owned());
                let subject = name.map_or_else(|| "this value".to_owned(), |n| format!("`{n}`"));
                let message = match &body.block(deref.block).insts[deref.inst] {
                    Inst::Store { place: Place::Index { .. } | Place::Dynamic { .. }, .. } => {
                        format!("{subject} is nil here, so assigning an element to it panics")
                    }
                    _ => format!("{subject} is nil here, so dereferencing it panics"),
                };
                cx.report(node, message).note("it is nil on every path that reaches this point").emit();
            }
        }
    }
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
