use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use crate::resource::{Names, acquisitions, uses};
use crate::scope::Scopes;
use crate::syntax::called;

/// `w := bufio.NewWriter(f)` in a function that never calls `w.Flush()`: the writer keeps
/// what it is given in a buffer and writes it out only when the buffer is full, so whatever
/// is in the buffer at the end never arrives. A compressing writer of `compress/gzip`,
/// `compress/zlib`, `compress/flate` or `archive/zip` writes its last block and trailer
/// only in `Close`.
///
/// The writer must be made by `NewWriter` or `NewWriterSize` of `bufio`, `NewWriter` of
/// `encoding/csv` or `text/tabwriter`, which need `Flush`, or by `NewWriter` or
/// `NewWriterLevel` of the compressing packages, which need `Close`, and go to a local
/// variable. The function must not call the method the writer needs, and the variable must
/// not leave the function.
pub(crate) struct WriterNotFlushed(RuleInfo);

impl WriterNotFlushed {
    pub(crate) fn new() -> Self {
        Self(info(
            "writer-not-flushed",
            Tier::Recommended,
            Level::Warning,
            &["bug", "resources"],
            "a buffering or compressing writer is never flushed or closed, so its last bytes are lost",
        ))
    }
}

impl Default for WriterNotFlushed {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for WriterNotFlushed {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        // The writers come from these packages, which a call can name only if imported.
        let packages: [&[u8]; 7] = [
            b"bufio",
            b"encoding/csv",
            b"text/tabwriter",
            b"compress/gzip",
            b"compress/zlib",
            b"compress/flate",
            b"archive/zip",
        ];
        if !packages.iter().any(|p| crate::scope::imports(cx.tree(), p)) {
            return;
        }
        let scopes = Scopes::of(cx);
        let mut names = Names::default();
        for acquired in acquisitions(cx, &scopes) {
            let Some((package, function)) = called(&scopes, acquired.call) else { continue };
            let needed: &[u8] = match (package, function) {
                (b"bufio", b"NewWriter" | b"NewWriterSize")
                | (b"encoding/csv" | b"text/tabwriter", b"NewWriter") => b"Flush",
                (
                    b"compress/gzip" | b"compress/zlib" | b"compress/flate",
                    b"NewWriter" | b"NewWriterLevel",
                )
                | (b"archive/zip", b"NewWriter") => b"Close",
                _ => continue,
            };
            let uses = uses(&scopes, &mut names, acquired.function, acquired.target);
            if uses.escapes || uses.methods.contains(&needed) {
                continue;
            }
            let name = String::from_utf8_lossy(acquired.name.text()).into_owned();
            let needed = String::from_utf8_lossy(needed);
            cx.report(
                acquired.call,
                format!("`{name}` is never given `{needed}`, so what it still holds is lost"),
            )
            .note(format!("call `{name}.{needed}()` when done and check its error"))
            .emit();
        }
    }
}
