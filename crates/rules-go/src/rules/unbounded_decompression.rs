use tx0_config::{Level, RuleInfo, Tier};
use tx0_go::kind::{CALL_EXPR, EXPR_LIST, NAME};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::scope::{Decl, Scopes, Target};
use crate::syntax::{arguments, called, unparen};

/// `io.Copy(dst, gzipReader)` or `io.ReadAll(zr)`: a few kilobytes of compressed input can
/// expand to gigabytes, so input from outside fills the disk or the memory of the process.
/// `io.CopyN` or an `io.LimitReader` around the reader stops at a size the program is
/// prepared for.
///
/// The reader must be a variable declared as the first result of `NewReader` of
/// `compress/gzip`, `compress/zlib`, `compress/flate` or `compress/bzip2`, and it must be
/// passed directly to `io.Copy`, `io.ReadAll` or `ioutil.ReadAll`, all resolved through the
/// imports.
pub(crate) struct UnboundedDecompression(RuleInfo);

impl UnboundedDecompression {
    pub(crate) fn new() -> Self {
        Self(info(
            "unbounded-decompression",
            Tier::Recommended,
            Level::Warning,
            &["security", "cwe-409"],
            "everything a decompressing reader produces is copied without a limit",
        ))
    }
}

impl Default for UnboundedDecompression {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for UnboundedDecompression {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[CALL_EXPR])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let tree = cx.tree();
        let compress = ["compress/gzip", "compress/zlib", "compress/flate", "compress/bzip2"];
        if !compress.iter().any(|p| crate::scope::imports(tree, p.as_bytes())) {
            return;
        }
        let scopes = Scopes::of(cx);
        for call in cx.nodes_of(CALL_EXPR) {
            let source = match (called(&scopes, call), arguments(call).as_slice()) {
                (Some((b"io", b"Copy")), [_, source])
                | (Some((b"io" | b"io/ioutil", b"ReadAll")), [source]) => *source,
                _ => continue,
            };
            let source = unparen(source);
            if source.kind() != NAME || !decompressing(&scopes, source) {
                continue;
            }
            let name = String::from_utf8_lossy(source.text()).into_owned();
            cx.report(call, format!("all that `{name}` decompresses is read without a limit"))
                .note("bound it with `io.CopyN` or `io.LimitReader`")
                .emit();
        }
    }
}

/// Whether a name refers to a variable that holds a decompressing reader.
fn decompressing(scopes: &Scopes<'_>, name: SyntaxNode<'_>) -> bool {
    first_of_call(scopes, name)
}

/// Whether the name is the first of the names declared by `zr, err := gzip.NewReader(r)`.
fn first_of_call(scopes: &Scopes<'_>, name: SyntaxNode<'_>) -> bool {
    let Target::Decl(Decl { node, .. }) = scopes.resolve(name) else { return false };
    let lists: Vec<_> = node.children().filter(|n| n.kind() == EXPR_LIST).collect();
    let [names, values] = lists.as_slice() else { return false };
    let mut values = values.children().map(unparen);
    let (Some(value), None) = (values.next(), values.next()) else { return false };
    if names.first_child().map(SyntaxNode::text) != Some(name.text()) {
        return false;
    }
    matches!(
        called(scopes, value),
        Some((b"compress/gzip" | b"compress/zlib" | b"compress/flate" | b"compress/bzip2", b"NewReader"))
    )
}
