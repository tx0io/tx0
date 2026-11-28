use tx0_c::kind::{LABEL, NAME};
use tx0_config::{Level, RuleInfo, Tier};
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
        let labels: Vec<_> = cx.nodes_of(LABEL).collect();
        if labels.is_empty() {
            return;
        }
        let scopes = Scopes::of(cx);
        // Macros that paste tokens with `##` can make the name of any label.
        let pasted = cx
            .nodes_of(tx0_c::kind::DEFINE_DIRECTIVE)
            .any(|d| d.tokens().any(|t| t.kind() == tx0_c::kind::HASH2));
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
    let filter = Filter::new(names);
    let ids = node.token_ids();
    for i in ids.clone() {
        let token = tokens[i as usize];
        // The first byte of an identifier is where it starts; most are ruled out by it.
        if token.kind != tx0_c::kind::IDENT
            || !text.get(token.start as usize).is_some_and(|&b| filter.first(b))
        {
            continue;
        }
        let word = tree.token(tx0_syntax::TokenId(i)).text();
        if filter.may_hold(word)
            && let Ok(found) = names.binary_search(&word)
        {
            counts[found] += 1;
        }
    }
    // The words in branches that are not read, from the trivia that lead the tokens.
    let pieces = |id: u32| tokens.get(id as usize).map_or(trivia.len(), |t| t.trivia as usize);
    for piece in pieces(ids.start)..pieces(ids.end) {
        if trivia[piece].kind != tx0_c::kind::INACTIVE {
            continue;
        }
        // The token the piece leads: the last one whose trivia start at or before it.
        let owner = tokens.partition_point(|t| t.trivia as usize <= piece) - 1;
        let token = tokens[owner];
        let end = tokens.get(owner + 1).map_or(text.len(), |t| t.start as usize);
        let start = trivia[piece].start as usize;
        let stop =
            trivia.get(piece + 1).map_or(end, |p| p.start as usize).min(token.start as usize).max(start);
        for word in text[start..stop].split(|c| !(c.is_ascii_alphanumeric() || *c == b'_')) {
            if filter.may_hold(word)
                && let Ok(found) = names.binary_search(&word)
            {
                counts[found] += 1;
            }
        }
    }
}

/// A quick test that rules out most words before they are searched among the names: the
/// first byte and the length of every name.
struct Filter {
    first: [u64; 4],
    shortest: usize,
    longest: usize,
}

impl Filter {
    fn new(names: &[&[u8]]) -> Self {
        let mut filter = Self { first: [0; 4], shortest: usize::MAX, longest: 0 };
        for name in names {
            let Some(&b) = name.first() else {
                // The empty name matches empty words; let every word through.
                filter.first = [u64::MAX; 4];
                filter.shortest = 0;
                continue;
            };
            filter.first[usize::from(b >> 6)] |= 1 << (b & 63);
            filter.shortest = filter.shortest.min(name.len());
            filter.longest = filter.longest.max(name.len());
        }
        filter
    }

    fn first(&self, b: u8) -> bool {
        self.first[usize::from(b >> 6)] & (1 << (b & 63)) != 0
    }

    fn may_hold(&self, word: &[u8]) -> bool {
        if word.len() < self.shortest || word.len() > self.longest {
            return false;
        }
        word.first().is_none_or(|&b| self.first(b))
    }
}
