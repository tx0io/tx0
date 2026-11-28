use tx0_c::kind::{DEFINE_DIRECTIVE, IFNDEF_DIRECTIVE, LINE_DIRECTIVE, NAME};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::directives::{Define, Directives};

/// `#ifndef PARSER_H` followed by `#define PARSRE_H`: the guard tests a name it never
/// defines, so a second inclusion reads the whole header again and its type definitions
/// fail to compile, or, with a header of macros only, silently redefine them.
///
/// The header's first directive must be `#ifndef` with a name, the next one a `#define`
/// of another name without parameters or body, and the group must end at the last
/// conditional directive of the file. A file that defines the tested name anywhere else
/// is left alone.
pub(crate) struct IncludeGuardDefinesOtherName(RuleInfo);

impl IncludeGuardDefinesOtherName {
    pub(crate) fn new() -> Self {
        Self(info(
            "include-guard-defines-other-name",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "a header's guard tests one macro and then defines another, so the guard never closes",
        ))
    }
}

impl Default for IncludeGuardDefinesOtherName {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for IncludeGuardDefinesOtherName {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !super::has_extension(cx.path(), "h") {
            return;
        }
        let directives = Directives::of(cx);
        let tree = cx.tree();
        let nodes: Vec<SyntaxNode<'_>> =
            directives.all.iter().map(|id| tree.node(*id)).filter(|n| n.kind() != LINE_DIRECTIVE).collect();
        let (Some(first), Some(second)) = (nodes.first(), nodes.get(1)) else { return };
        if first.kind() != IFNDEF_DIRECTIVE || second.kind() != DEFINE_DIRECTIVE {
            return;
        }
        let Some(tested) = first.child(NAME).and_then(SyntaxNode::first_token) else { return };
        let Some(define) = Define::of(*second) else { return };
        if define.params.is_some() || !define.body_tokens().is_empty() || define.name.text() == tested.text()
        {
            return;
        }
        // The group closes at the last conditional directive.
        let index = |node: SyntaxNode<'_>| directives.all.iter().position(|id| *id == node.id());
        let Some(open) = index(*first) else { return };
        let last_conditional = directives
            .all
            .iter()
            .rposition(|id| crate::syntax::CONDITIONALS.contains(&tree.node(*id).kind()));
        if directives.end_of(open) != last_conditional {
            return;
        }
        let defined_elsewhere =
            cx.nodes_of(DEFINE_DIRECTIVE).filter_map(Define::of).any(|d| d.name.text() == tested.text());
        if defined_elsewhere {
            return;
        }
        let tested_name = String::from_utf8_lossy(tested.text()).into_owned();
        let defined_name = String::from_utf8_lossy(define.name.text()).into_owned();
        let Some(name_node) = second.child(NAME) else { return };
        cx.report(name_node, format!("the guard tests `{tested_name}` but defines `{defined_name}`"))
            .note("a second inclusion reads the header again; define the name the guard tests")
            .emit();
    }
}
