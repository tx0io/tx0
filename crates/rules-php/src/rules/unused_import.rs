use std::collections::HashSet;

use tx0_config::{Level, RuleInfo, Tier};
use tx0_php::kind::{IDENT, LINE_COMMENT, QUALIFIED_NAME, USE_DECL};
use tx0_rule::{Context, Rule};
use tx0_syntax::TriviaClass;

use super::imports::imports;
use super::info;

/// A `use` import whose name the file never mentions: the import does nothing and makes
/// the file look as if it depended on the class. Names in documentation and block
/// comments count as mentions, since such comments name types that tools read.
pub(crate) struct UnusedImport(RuleInfo);

impl UnusedImport {
    pub(crate) fn new() -> Self {
        Self(info(
            "unused-import",
            Tier::Recommended,
            Level::Warning,
            &["smell"],
            "a name imported with `use` is never mentioned",
        ))
    }
}

fn words(text: &str) -> impl Iterator<Item = &str> {
    text.split(|c: char| !(c.is_alphanumeric() || c == '_' || c == '\\')).filter_map(|w| w.split('\\').next())
}

impl Rule for UnusedImport {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let all = imports(cx);
        if all.is_empty() {
            return;
        }
        let tree = cx.tree();
        // Whether each token is part of a `use` declaration.
        let mut in_use = vec![false; tree.tokens().len()];
        for range in cx.nodes_of(USE_DECL).map(tx0_syntax::SyntaxNode::token_ids) {
            for id in range {
                in_use[id as usize] = true;
            }
        }
        // Only the names that some import declares matter; the words of the file are
        // compared with them through one reused buffer.
        let wanted: HashSet<String> = all.iter().map(|i| i.alias.to_ascii_lowercase()).collect();
        let mut mentioned: HashSet<String> = HashSet::new();
        let mut buffer = String::new();
        let mut mention = |word: &str| {
            buffer.clear();
            buffer.push_str(word);
            buffer.make_ascii_lowercase();
            if wanted.contains(buffer.as_str()) && !mentioned.contains(buffer.as_str()) {
                mentioned.insert(buffer.clone());
            }
        };
        for (i, token) in tree.tokens().iter().enumerate() {
            let id = u32::try_from(i).unwrap_or(u32::MAX);
            let t = tree.token(tx0_syntax::TokenId(id));
            for piece in t.leading_trivia() {
                if piece.class() == TriviaClass::Comment && piece.kind() != LINE_COMMENT {
                    words(&String::from_utf8_lossy(piece.text())).for_each(&mut mention);
                }
            }
            if !matches!(token.kind, IDENT | QUALIFIED_NAME) || in_use[i] {
                continue;
            }
            let text = String::from_utf8_lossy(t.text());
            let first = text.trim_start_matches('\\');
            // A fully qualified name does not use an import.
            if text.starts_with('\\') {
                continue;
            }
            mention(first.split('\\').next().unwrap_or(first));
        }
        for import in &all {
            let alias = import.alias.to_ascii_lowercase();
            if mentioned.contains(&alias) {
                continue;
            }
            let name = import.alias.clone();
            cx.report(import.item, format!("`{name}` is imported but never used"))
                .note("remove the import")
                .emit();
        }
    }
}
