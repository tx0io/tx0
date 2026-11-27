use tx0_config::{Level, ParamValue, RuleInfo, Tier};
use tx0_python::kind::{BLOCK, FUNCTION_DEF, IDENT};
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use crate::metrics::name_span;
use crate::syntax::same_statements;

use super::info_with;

/// Two functions with the same body, token for token, are a copy that will drift: a fix to
/// one is easily missed in the other. One can call the other, or both can share a helper.
/// Compared are bodies with at least `min-lines` statements directly in them; methods
/// are compared within their class and module-level functions with each other. The later
/// function is reported.
pub(crate) struct DuplicateFunctionBody(RuleInfo);

impl DuplicateFunctionBody {
    pub(crate) fn new() -> Self {
        Self(info_with(
            "duplicate-function-body",
            Tier::Strict,
            Level::Warning,
            &["maintainability"],
            "two functions of a file have the same body",
            &[("min-lines", ParamValue::Integer(3), "the fewest statements a body needs to be compared")],
        ))
    }
}

impl Default for DuplicateFunctionBody {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for DuplicateFunctionBody {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let min = usize::try_from(cx.integer("min-lines")).unwrap_or(usize::MAX);
        let mut groups: Vec<(Option<tx0_syntax::NodeId>, Vec<SyntaxNode<'_>>)> = Vec::new();
        for function in cx.nodes_of(FUNCTION_DEF) {
            let Some(body) = function.child(BLOCK) else { continue };
            let statements = body.children().count();
            if statements < min {
                continue;
            }
            let owner =
                function.parent().and_then(tx0_syntax::SyntaxNode::parent).map(tx0_syntax::SyntaxNode::id);
            match groups.iter_mut().find(|(o, _)| *o == owner) {
                Some((_, list)) => list.push(function),
                None => groups.push((owner, vec![function])),
            }
        }
        let mut found = Vec::new();
        for (_, functions) in &groups {
            for (at, later) in functions.iter().enumerate() {
                let Some(body) = later.child(BLOCK) else { continue };
                let earlier =
                    functions[..at].iter().find(|e| e.child(BLOCK).is_some_and(|b| same_statements(b, body)));
                if let Some(earlier) = earlier {
                    found.push((*later, *earlier));
                }
            }
        }
        found.sort_by_key(|(l, _)| l.id());
        for (later, earlier) in found {
            let Some(span) = name_span(later) else { continue };
            let name = earlier
                .child_token(IDENT)
                .map_or(String::new(), |t| String::from_utf8_lossy(t.text()).into_owned());
            cx.report_span(
                span,
                crate::symbol(later),
                format!("this function has the same body as `{name}`"),
            )
            .label(earlier, "the same body")
            .emit();
        }
    }
}
