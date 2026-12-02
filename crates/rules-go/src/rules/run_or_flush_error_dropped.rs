use tx0_config::{Level, RuleInfo, Tier};
use tx0_go::kind::{EXPR_STMT, NAME};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::scope::{Decl, DeclKind, Scopes, Target};
use crate::syntax::{called, declared_call, method_call, statement_call, unparen};

/// `cmd.Run()` or `w.Flush()` as a statement: a command that fails, or a buffered write
/// that fails when it is flushed, reports it only through the error, which nothing reads,
/// so the program goes on as if the command had run or the output had been written.
///
/// Reported are expression statements that call `Run` or `Start` on a command made by
/// `exec.Command` or `exec.CommandContext`, or `Flush` on a writer made by `bufio`,
/// `compress/gzip`, `compress/zlib`, `compress/flate`, `archive/tar` or `archive/zip`,
/// directly on the call or on a local variable declared with it, outside test files.
/// `_ = cmd.Run()` says that the error is dropped on purpose, and so does a comment on the
/// line that says the error is ignored. `Wait` is left alone, since it is often called
/// after the process was killed, when its error is expected.
pub(crate) struct RunOrFlushErrorDropped(RuleInfo);

impl RunOrFlushErrorDropped {
    pub(crate) fn new() -> Self {
        Self(info(
            "run-or-flush-error-dropped",
            Tier::Strict,
            Level::Warning,
            &["bug"],
            "the error of running a command or of flushing a buffered writer is dropped",
        ))
    }
}

impl Default for RunOrFlushErrorDropped {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for RunOrFlushErrorDropped {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[EXPR_STMT]).text(&["Run()", "Start()", "Flush()"])
    }

    fn check(&self, cx: &mut Context<'_>) {
        if cx.path().ends_with("_test.go") {
            return;
        }
        let scopes = Scopes::of(cx);
        let text = cx.text();
        for stmt in cx.nodes_of(EXPR_STMT) {
            let Some(call) = statement_call(stmt) else { continue };
            let Some((receiver, method)) = method_call(call) else { continue };
            if !matches!(method, b"Run" | b"Start" | b"Flush") {
                continue;
            }
            let Some((package, constructor)) = made_by(&scopes, unparen(receiver)) else { continue };
            let command = package == b"os/exec" && matches!(constructor, b"Command" | b"CommandContext");
            let flushed = matches!(
                (package, constructor),
                (b"bufio", b"NewWriter" | b"NewWriterSize")
                    | (b"compress/gzip" | b"compress/zlib", b"NewWriter" | b"NewWriterLevel")
                    | (b"compress/flate" | b"archive/tar" | b"archive/zip", b"NewWriter")
            );
            if !((command && method != b"Flush") || (flushed && method == b"Flush")) {
                continue;
            }
            if ignored_by_comment(text, stmt) {
                continue;
            }
            let package = package.rsplit(|&b| b == b'/').next().unwrap_or(package);
            let function = format!(
                "{}.{}(...).{}",
                String::from_utf8_lossy(package),
                String::from_utf8_lossy(constructor),
                String::from_utf8_lossy(method)
            );
            cx.report(call, format!("the error of `{function}` is dropped"))
                .note("check it, or assign it to `_` to show that it is dropped on purpose")
                .emit();
        }
    }
}

/// The function of an imported package that made a value: the call itself, or the call a
/// local variable was declared with.
fn made_by<'a>(scopes: &Scopes<'a>, value: SyntaxNode<'_>) -> Option<(&'a [u8], &'a [u8])> {
    if value.kind() == NAME {
        let Target::Decl(decl @ Decl { kind: DeclKind::Var, .. }) = scopes.resolve(value) else {
            return None;
        };
        return called(scopes, declared_call(decl)?);
    }
    called(scopes, value)
}

/// Whether the line of a statement, or the line before it, has a comment saying that the
/// error is ignored.
fn ignored_by_comment(text: &str, stmt: SyntaxNode<'_>) -> bool {
    let start = usize::try_from(stmt.text_range().start).unwrap_or(0).min(text.len());
    let line_start = text[..start].rfind('\n').map_or(0, |p| p + 1);
    let before_start = text[..line_start.saturating_sub(1)].rfind('\n').map_or(0, |p| p + 1);
    let end = text[start..].find('\n').map_or(text.len(), |p| start + p);
    let lines = text[before_start..end].to_ascii_lowercase();
    lines.contains("//") && lines.contains("ignor")
}
