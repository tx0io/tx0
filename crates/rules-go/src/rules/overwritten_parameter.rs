use tx0_config::{Level, RuleInfo, Tier};
use tx0_dataflow::needed_values;
use tx0_diagnostics::Span;
use tx0_go::kind::{ASSIGN_STMT, EXPR_LIST, INC_DEC_STMT, NAME, RANGE_CLAUSE, SHORT_VAR_DECL};
use tx0_ir::{BlockId, BodyFlags, Def};
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::lower::Lowering;
use crate::scope::{Decl, DeclKind, Scopes, Target};

/// ```go
/// func scale(v, factor float64) float64 {
///     factor = 2
///     return v * factor
/// }
/// ```
/// The parameter is assigned before anything reads it, so the argument of every caller is
/// ignored. Either the assignment is left over from testing, or another variable was
/// meant.
///
/// The rule follows each function through the shared IR and asks the dataflow analysis
/// whether the value a parameter arrives with is needed on any path. Reported are
/// parameters whose value is never needed although the function assigns the parameter
/// later; a parameter that is merely unused is left alone. Functions with constructs the
/// lowering does not understand are skipped.
pub(crate) struct OverwrittenParameter(RuleInfo);

impl OverwrittenParameter {
    pub(crate) fn new() -> Self {
        Self(info(
            "overwritten-parameter",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "a parameter is assigned before its value is read, so the argument is ignored",
        ))
    }
}

impl Default for OverwrittenParameter {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for OverwrittenParameter {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let lowered = Lowering::all(cx);
        let scopes = Scopes::of(cx);
        let mut found = Vec::new();
        for lowered in lowered.iter().flat_map(|f| f.iter()) {
            let body = &lowered.body;
            if body.flags.contains(BodyFlags::OPAQUE) {
                continue;
            }
            let params = body.params.len();
            let mut needed: Option<Vec<bool>> = None;
            for (index, value) in body.values.iter().enumerate() {
                let Def::Param { block: BlockId::ENTRY, index: at } = value.def else { continue };
                let Some(name) = value.name else { continue };
                if at as usize >= params || body.symbol(name) == "_" {
                    continue;
                }
                let function = cx.tree().node(lowered.node);
                if !assigns(&scopes, function, value.span.start, body.symbol(name)) {
                    continue;
                }
                let needed = needed.get_or_insert_with(|| needed_values(body));
                if !needed[index] {
                    found.push((value.span, body.symbol(name).to_owned()));
                }
            }
        }
        found.sort();
        found.dedup();
        let root = cx.tree().root();
        for (at, name) in found {
            let decl = crate::syntax::covering_range(root, at.start, at.end);
            let symbol = crate::symbol(decl);
            // The parameter's own name, rather than the whole declaration it shares.
            let token =
                decl.child_tokens().find(|t| t.kind() == tx0_go::kind::IDENT && t.text() == name.as_bytes());
            let range = token
                .map_or(Span::new(at.start, at.end), |t| Span::new(t.text_range().start, t.text_range().end));
            cx.report_span(
                range,
                symbol,
                format!("the parameter `{name}` is assigned before its value is read"),
            )
            .note("the argument of every caller is ignored")
            .emit();
        }
    }
}

/// Whether a function assigns or steps the parameter `name` declared by the parameter
/// declaration that starts at `declared`.
fn assigns(scopes: &Scopes<'_>, function: SyntaxNode<'_>, declared: u32, name: &str) -> bool {
    function.descendants().filter(|n| n.kind() == NAME).any(|n| {
        let Some(parent) = n.parent() else { return false };
        let target = parent.kind() == INC_DEC_STMT
            || (parent.kind() == EXPR_LIST
                && parent.parent().is_some_and(|p| {
                    [ASSIGN_STMT, SHORT_VAR_DECL, RANGE_CLAUSE].contains(&p.kind()) && p.first_child() == Some(parent)
                }));
        target
            && n.text() == name.as_bytes()
            && matches!(scopes.resolve(n), Target::Decl(Decl { kind: DeclKind::Param, node, .. }) if node.text_range().start == declared)
    })
}
