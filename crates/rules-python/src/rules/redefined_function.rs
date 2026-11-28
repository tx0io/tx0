use std::collections::HashMap;

use tx0_config::{Level, RuleInfo, Tier};
use tx0_diagnostics::Span;
use tx0_python::kind::{BLOCK, CLASS_DEF, DECORATOR, FUNCTION_DEF, IDENT, MODULE};
use tx0_rule::{Context, Rule};
use tx0_syntax::{SyntaxNode, SyntaxToken};

use super::info;
use crate::scope::{Scopes, Target};

/// A function or class defined again in the same block before anything used the first
/// definition: the first one is replaced without ever being called, which usually means a
/// copied test or method kept its old name.
///
/// The first definition must have no decorators, since a decorator such as `@overload`,
/// `@property` or a registration can make use of it. Any mention of the name between the
/// two definitions, including in the decorators of the second, counts as a use, and so does
/// a mention in a function defined in between, which may run later. Scripts split into
/// notebook cells by `# %%` comments are run cell by cell, so a definition can be used
/// interactively before the next cell replaces it; definitions in different cells are left
/// alone.
pub(crate) struct RedefinedFunction(RuleInfo);

impl RedefinedFunction {
    pub(crate) fn new() -> Self {
        Self(info(
            "redefined-function",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "a function or class is defined again before the first definition is used",
        ))
    }
}

impl Default for RedefinedFunction {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for RedefinedFunction {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut scopes = None;
        let mut lists: Vec<SyntaxNode<'_>> = cx.nodes_of(MODULE).chain(cx.nodes_of(BLOCK)).collect();
        lists.sort_unstable_by_key(|n| n.id().0);
        let mut definitions: Vec<(SyntaxNode<'_>, SyntaxToken<'_>)> = Vec::new();
        // For each definition, the next one of the same name.
        let mut next: Vec<Option<usize>> = Vec::new();
        let mut last: HashMap<&[u8], usize> = HashMap::new();
        for list in lists {
            definitions.clear();
            definitions.extend(list.children().filter_map(|n| Some((n, definition(n)?))));
            if definitions.len() < 2 {
                continue;
            }
            next.clear();
            next.resize(definitions.len(), None);
            last.clear();
            for (at, (_, name)) in definitions.iter().enumerate().rev() {
                next[at] = last.insert(name.text(), at);
            }
            for (at, &(first, name)) in definitions.iter().enumerate() {
                if first.child(DECORATOR).is_some() || name.text() == b"_" {
                    continue;
                }
                let Some((second, again)) = next[at].map(|i| definitions[i]) else {
                    continue;
                };
                let scopes = scopes.get_or_insert_with(|| Scopes::of(cx));
                let Target::Variable(var) = scopes.resolve_token(name) else { continue };
                let (from, to) = (first.text_range().end, again.text_range().start);
                if scopes.references(var).any(|t| (from..to).contains(&t.text_range().start)) {
                    continue;
                }
                let between = cx.text().get(from as usize..to as usize).unwrap_or("");
                if between
                    .lines()
                    .any(|line| line.trim_start().starts_with("# %%") || line.starts_with("#%%"))
                {
                    continue;
                }
                let what = if second.kind() == CLASS_DEF { "class" } else { "function" };
                let text = String::from_utf8_lossy(name.text()).into_owned();
                let range = again.text_range();
                cx.report_span(
                    Span::new(range.start, range.end),
                    crate::symbol(second),
                    format!("the {what} `{text}` is defined again, and the earlier definition is never used"),
                )
                .emit();
            }
        }
    }
}

/// The name a `def` or `class` statement defines.
fn definition(stmt: SyntaxNode<'_>) -> Option<SyntaxToken<'_>> {
    [FUNCTION_DEF, CLASS_DEF].contains(&stmt.kind()).then(|| stmt.child_token(IDENT)).flatten()
}
