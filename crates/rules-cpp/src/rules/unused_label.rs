use tx0_config::{Level, RuleInfo, Tier};
use tx0_cpp::kind::{LABEL, NAME};
use tx0_rule::{Context, Rule};

use super::info;
use crate::scope::Scopes;
use crate::syntax::recovered;

/// A label that no `goto` names is noise, and often a sign that the `goto` meant for it
/// names another label.
///
/// The name must occur nowhere else in the code of the file, also not in macros or in
/// branches of conditional directives that are not read. A file whose macros paste tokens
/// with `##` is left alone, since they can make any name.
pub(crate) struct UnusedLabel(RuleInfo);

impl UnusedLabel {
    pub(crate) fn new() -> Self {
        Self(info(
            "unused-label",
            Tier::Recommended,
            Level::Warning,
            &["smell"],
            "a label is never the target of a `goto`",
        ))
    }
}

impl Default for UnusedLabel {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for UnusedLabel {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        let labels: Vec<_> = cx.nodes_of(LABEL).collect();
        if labels.is_empty() {
            return;
        }
        // Macros that paste tokens with `##` can make the name of any label.
        let pasted = cx
            .nodes_of(tx0_cpp::kind::DEFINE_DIRECTIVE)
            .any(|d| d.tokens().any(|t| t.kind() == tx0_cpp::kind::HASH2));
        if pasted {
            return;
        }
        let mut names: Vec<&[u8]> = labels
            .iter()
            .filter_map(|l| l.child(NAME).and_then(tx0_syntax::SyntaxNode::first_token))
            .map(tx0_syntax::SyntaxToken::text)
            .collect();
        names.sort_unstable();
        names.dedup();
        let counts = uses(cx.tree(), &names);
        for label in labels {
            let Some(name) = label.child(NAME).and_then(tx0_syntax::SyntaxNode::first_token) else {
                continue;
            };
            let Ok(index) = names.binary_search(&name.text()) else { continue };
            if counts[index] > 1
                || recovered(label)
                || crate::syntax::in_macro_use(label, |n| super::known_function(&scopes, n))
            {
                continue;
            }
            let text = String::from_utf8_lossy(name.text()).into_owned();
            cx.report(label, format!("the label `{text}` is never used")).emit();
        }
    }
}

/// How often each of the names occurs in the code of the file, as an identifier or as a
/// word in a branch of a conditional directive that is not read; comments do not count.
pub(crate) fn uses(tree: &tx0_syntax::SyntaxTree, names: &[&[u8]]) -> Vec<u32> {
    let mut counts = vec![0; names.len()];
    count_in(tree.root(), names, &mut counts);
    counts
}

/// How often each of the names occurs in the code of a node, as [`uses`] counts.
pub(crate) fn uses_in(node: tx0_syntax::SyntaxNode<'_>, names: &[&[u8]]) -> Vec<u32> {
    let mut counts = vec![0; names.len()];
    count_in(node, names, &mut counts);
    counts
}

fn count_in(node: tx0_syntax::SyntaxNode<'_>, names: &[&[u8]], counts: &mut [u32]) {
    let tree = node.tree();
    let text = tree.text();
    let tokens = tree.tokens();
    let trivia = tree.trivia();
    for i in node.token_ids() {
        let index = i as usize;
        let token = tokens[index];
        let end = tokens.get(index + 1).map_or(text.len(), |t| t.start as usize);
        if token.kind == tx0_cpp::kind::IDENT {
            let word = tree.token(tx0_syntax::TokenId(i)).text();
            if let Ok(found) = names.binary_search(&word) {
                counts[found] += 1;
            }
        }
        let pieces_end = tokens.get(index + 1).map_or(trivia.len(), |t| t.trivia as usize);
        for piece in token.trivia as usize..pieces_end {
            if trivia[piece].kind != tx0_cpp::kind::INACTIVE {
                continue;
            }
            let start = trivia[piece].start as usize;
            let stop =
                trivia.get(piece + 1).map_or(end, |p| p.start as usize).min(token.start as usize).max(start);
            for word in text[start..stop].split(|c| !(c.is_ascii_alphanumeric() || *c == b'_')) {
                if let Ok(found) = names.binary_search(&word) {
                    counts[found] += 1;
                }
            }
        }
    }
}
