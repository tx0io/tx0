use std::collections::HashSet;

use tx0_config::{Level, RuleInfo, Tier};
use tx0_diagnostics::Applicability;
use tx0_rule::{Context, Rule};

use super::info;
use super::support::{Occurrences, imports, remove_line};

/// An import whose name the file never uses adds a dependency the code does not have, and
/// leaves readers looking for where it is needed.
///
/// A single-type or single-static import counts as used when its simple name appears as an
/// identifier anywhere outside the imports, or as a word in a documentation comment, where
/// links such as `{@link Foo}` refer to it. Imports on demand (`.*`) are left alone. The
/// fix removes the import.
pub(crate) struct UnusedImport(RuleInfo);

impl UnusedImport {
    pub(crate) fn new() -> Self {
        Self(info(
            "unused-import",
            Tier::Recommended,
            Level::Warning,
            &["style"],
            "an imported name is not used in the file",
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
        let decls = imports(cx);
        if decls.is_empty() {
            return;
        }
        let occurrences = Occurrences::of(cx);
        let tree = cx.tree();
        // The import declarations and the name of the package, where names do not count as uses.
        let skip: Vec<(u32, u32)> = decls
            .iter()
            .map(|d| (d.node.text_range().start, d.node.text_range().end))
            .chain(
                cx.nodes_of(tx0_java::kind::PACKAGE_DECL)
                    .filter_map(|p| p.child(tx0_java::kind::QUALIFIED_NAME))
                    .map(|q| (q.text_range().start, q.text_range().end)),
            )
            .collect();
        let mut found = Vec::new();
        let mut docs = None;
        for decl in decls {
            if decl.on_demand {
                continue;
            }
            let simple = decl.path.rsplit('.').next().unwrap_or(&decl.path);
            if !used(tree, &occurrences, &skip, &mut docs, simple) {
                found.push((decl.node, decl.path.clone()));
            }
        }
        for (node, path) in found {
            let edit = remove_line(cx.text(), node);
            cx.report(node, format!("`{path}` is imported but not used"))
                .fix(Applicability::Safe, "remove the import", vec![edit])
                .emit();
        }
    }
}

/// Whether a simple name is used outside the imports: as an identifier, or as a word of a
/// documentation comment.
fn used<'a>(
    tree: &'a tx0_syntax::SyntaxTree,
    occurrences: &Occurrences,
    skip: &[(u32, u32)],
    docs: &mut Option<Docs<'a>>,
    name: &str,
) -> bool {
    let text = tree.text();
    let inside: usize =
        skip.iter().map(|(from, to)| occurrences.count_in(text, name.as_bytes(), *from, *to)).sum();
    if occurrences.count(text, name.as_bytes()) > inside {
        return true;
    }
    // Reached only for names that no identifier uses; the documentation comments are
    // collected once for all of them.
    let docs = docs.get_or_insert_with(|| Docs::of(tree));
    let name = name.as_bytes();
    if !name.is_empty() && name.iter().all(|b| part(*b)) {
        return docs.words.contains(name);
    }
    docs.comments.iter().any(|comment| has_word(comment, name))
}

/// The documentation comments of a file, and the words they are made of: the longest runs
/// of letters, digits, `_` and `$`.
struct Docs<'a> {
    comments: Vec<&'a [u8]>,
    words: HashSet<&'a [u8]>,
}

impl<'a> Docs<'a> {
    fn of(tree: &'a tx0_syntax::SyntaxTree) -> Self {
        let count = u32::try_from(tree.tokens().len()).unwrap_or(u32::MAX);
        let comments: Vec<&[u8]> = (0..count)
            .flat_map(|i| tree.token(tx0_syntax::TokenId(i)).leading_trivia())
            .filter(|piece| piece.kind() == tx0_java::kind::DOC_COMMENT)
            .map(tx0_syntax::TriviaPiece::text)
            .collect();
        let words = comments
            .iter()
            .flat_map(|comment| comment.split(|b| !part(*b)))
            .filter(|word| !word.is_empty())
            .collect();
        Self { comments, words }
    }
}

/// Whether a byte can be part of a name next to a word.
fn part(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_' || b == b'$'
}

/// Whether `word` occurs in `text` with no letter, digit or underscore on either side.
fn has_word(text: &[u8], word: &[u8]) -> bool {
    if word.is_empty() {
        // An import being typed, such as `import a.;`, names nothing.
        return false;
    }
    text.windows(word.len()).enumerate().any(|(i, w)| {
        w == word && (i == 0 || !part(text[i - 1])) && text.get(i + word.len()).is_none_or(|b| !part(*b))
    })
}
