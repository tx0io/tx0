use std::collections::HashSet;

use tx0_config::{Level, RuleInfo, Tier};
use tx0_diagnostics::Applicability;
use tx0_diagnostics::Edit;
use tx0_diagnostics::Span;
use tx0_kotlin::kind::*;
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::syntax::*;

/// An import whose name appears nowhere in the file, neither in code nor in a documentation
/// link, does nothing and misleads readers about the file's dependencies. Imports of names that
/// operators and delegates call by convention, such as `getValue` or `plus`, are left alone,
/// and so are imports with `*`.
pub(crate) struct UnusedImport(RuleInfo);

impl UnusedImport {
    pub(crate) fn new() -> Self {
        Self(info(
            "unused-import",
            Tier::Recommended,
            Level::Warning,
            &["smell"],
            "an import is not used in the file",
        ))
    }
}

impl Default for UnusedImport {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for UnusedImport {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let tree = cx.tree();
        // The names the imports bring in; only these are looked for among the tokens.
        let imports: Vec<(SyntaxNode<'_>, SyntaxNode<'_>, String)> = cx
            .nodes_of(IMPORT_DIRECTIVE)
            .filter(|import| import.child_token(STAR).is_none())
            .filter_map(|import| {
                let qualified = import.child(QUALIFIED_NAME)?;
                let name = match import.child(IMPORT_ALIAS).and_then(|a| a.child(NAME)) {
                    Some(alias) => text(alias).trim_matches('`').to_owned(),
                    None => qualified
                        .last_token()
                        .map(|t| token_text(t).trim_matches('`').to_owned())
                        .unwrap_or_default(),
                };
                Some((import, qualified, name))
            })
            .collect();
        if imports.is_empty() {
            return;
        }
        let wanted: HashSet<&str> = imports.iter().map(|(_, _, name)| name.as_str()).collect();
        let mut used: HashSet<&str> = HashSet::new();
        let mut documented = String::new();
        // The package header and the imports are children of the file, so their ranges are
        // enough to leave out their names without looking up the ancestors of each token.
        let headers: Vec<_> = tree
            .root()
            .children()
            .filter(|c| c.kind() == IMPORT_DIRECTIVE || c.kind() == PACKAGE_HEADER)
            .map(SyntaxNode::text_range)
            .collect();
        for token in tree.root().tokens() {
            for piece in token.leading_trivia() {
                if piece.kind() == DOC_COMMENT {
                    documented.push_str(std::str::from_utf8(piece.text()).unwrap_or(""));
                }
            }
            if !NAME_TOKENS.contains(token.kind()) {
                continue;
            }
            // The headers are children of the file in text order, so they are sorted.
            let at = token.text_range().start;
            let header = headers.partition_point(|r| r.end <= at);
            if headers.get(header).is_some_and(|r| r.start <= at && at < r.end) {
                continue;
            }
            if let Some(name) = wanted.get(token_text(token).trim_matches('`')) {
                used.insert(name);
            }
        }
        for (import, qualified, name) in &imports {
            let (import, qualified) = (*import, *qualified);
            if used.contains(name.as_str())
                || CONVENTIONS.contains(&name.as_str())
                || name.starts_with("component")
                || mentioned_in(&documented, name)
            {
                continue;
            }
            let edit = remove_line(cx.text(), import);
            cx.report(import, format!("`{}` is imported and not used", one_line(qualified)))
                .fix(Applicability::Safe, "remove the import", vec![edit])
                .emit();
        }
    }
}

/// Names that the language calls by convention: operators, delegates, iteration and
/// destructuring.
const CONVENTIONS: &[&str] = &[
    "getValue",
    "setValue",
    "provideDelegate",
    "plus",
    "minus",
    "times",
    "div",
    "rem",
    "mod",
    "rangeTo",
    "rangeUntil",
    "contains",
    "get",
    "set",
    "invoke",
    "iterator",
    "next",
    "hasNext",
    "compareTo",
    "inc",
    "dec",
    "not",
    "unaryMinus",
    "unaryPlus",
    "plusAssign",
    "minusAssign",
    "timesAssign",
    "divAssign",
    "remAssign",
    "equals",
    "hashCode",
    "toString",
    "assign",
];

/// Whether documentation mentions a name as a word, as in `[Sink]`, `@see Sink.timeout` or
/// `[Modifier.padding]`, which the documentation tools resolve through the imports.
fn mentioned_in(documentation: &str, name: &str) -> bool {
    let part = |c: Option<char>| c.is_some_and(|c| c.is_alphanumeric() || c == '_');
    documentation.match_indices(name).any(|(at, _)| {
        !part(documentation[..at].chars().next_back())
            && !part(documentation[at + name.len()..].chars().next())
    })
}

/// An edit that removes a node and the line break after it.
fn remove_line(text: &str, node: SyntaxNode<'_>) -> Edit {
    let range = node.text_range();
    let mut end = range.end as usize;
    if text[end..].starts_with("\r\n") {
        end += 2;
    } else if text[end..].starts_with('\n') {
        end += 1;
    }
    Edit { span: Span::new(range.start, u32::try_from(end).unwrap_or(range.end)), replacement: String::new() }
}
