use tx0_config::{Level, RuleInfo, Tier};
use tx0_go::kind::{CALL_EXPR, IDENT, NAME, RANGE_CLAUSE, SELECTOR_EXPR, SHORT_VAR_DECL};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::scope::{self, Decl, Scopes, Target};
use crate::syntax::{arguments, called, enclosing_function, method_call, unparen};

/// `filepath.Join(dest, header.Name)` for an entry of a tar or zip archive: entry names are
/// chosen by whoever made the archive, and a name such as `../../etc/cron.d/job` or an
/// absolute path makes the joined path point outside `dest`, so extracting writes files
/// anywhere the process may. `filepath.IsLocal` on the name, or a check that the joined
/// path still starts with the cleaned directory, keeps extraction inside.
///
/// Reported is a call of `filepath.Join` or `path.Join` with an argument `x.Name` where `x`
/// is the value of a range over `r.File`, with `archive/zip` imported, or the first result
/// of a call of `Next()`, with `archive/tar` imported. The function must not call
/// `filepath.IsLocal`, `filepath.Rel`, `strings.HasPrefix` or `strings.Contains`, any of
/// which may be the check.
pub(crate) struct ArchiveEntryPath(RuleInfo);

impl ArchiveEntryPath {
    pub(crate) fn new() -> Self {
        Self(info(
            "archive-entry-path",
            Tier::Recommended,
            Level::Warning,
            &["security", "cwe-22"],
            "the name of an archive entry is joined to a directory without checking that it stays inside",
        ))
    }
}

impl Default for ArchiveEntryPath {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ArchiveEntryPath {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[CALL_EXPR])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let tree = cx.tree();
        let zip = scope::imports(tree, b"archive/zip");
        let tar = scope::imports(tree, b"archive/tar");
        if !zip && !tar {
            return;
        }
        let scopes = Scopes::of(cx);
        for call in cx.nodes_of(CALL_EXPR) {
            if !matches!(called(&scopes, call), Some((b"path/filepath" | b"path", b"Join"))) {
                continue;
            }
            for arg in arguments(call).into_iter().map(unparen) {
                if arg.kind() != SELECTOR_EXPR || arg.child_token(IDENT).is_none_or(|t| t.text() != b"Name") {
                    continue;
                }
                let Some(entry) = arg.first_child().filter(|e| e.kind() == NAME) else { continue };
                if !archive_entry(&scopes, entry, zip, tar) {
                    continue;
                }
                let checked = enclosing_function(call).is_some_and(|f| {
                    f.descendants().filter(|n| n.kind() == CALL_EXPR).any(|c| {
                        matches!(
                            called(&scopes, c),
                            Some(
                                (b"path/filepath", b"IsLocal" | b"Rel")
                                    | (b"strings", b"HasPrefix" | b"Contains")
                            )
                        )
                    })
                });
                if checked {
                    continue;
                }
                let text = cx.text_of(arg).to_owned();
                cx.report(arg, format!("`{text}` comes from the archive and may lead outside the directory"))
                    .note("reject names for which `filepath.IsLocal` is false before joining them")
                    .emit();
            }
        }
    }
}

/// Whether a name refers to an entry of an archive: the value of `range r.File` in a file
/// importing `archive/zip`, or the first result of `x.Next()` in one importing
/// `archive/tar`.
fn archive_entry(scopes: &Scopes<'_>, entry: SyntaxNode<'_>, zip: bool, tar: bool) -> bool {
    let Target::Decl(Decl { node, .. }) = scopes.resolve(entry) else { return false };
    if zip && node.kind() == RANGE_CLAUSE {
        let over = node.children().last().map(unparen);
        return over.is_some_and(|o| {
            o.kind() == SELECTOR_EXPR && o.child_token(IDENT).is_some_and(|t| t.text() == b"File")
        });
    }
    if tar && node.kind() == SHORT_VAR_DECL {
        let value = node.children().last().and_then(SyntaxNode::first_child).map(unparen);
        return value.and_then(method_call).is_some_and(|(_, m)| m == b"Next");
    }
    false
}
