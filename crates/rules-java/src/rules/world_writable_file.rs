use tx0_config::{Level, RuleInfo, Tier};
use tx0_java::kind::{FALSE_KW, LITERAL, TRUE_KW};
use tx0_rule::{Context, Rule};
use tx0_syntax::{SyntaxKind, SyntaxNode};

use super::info;
use crate::scope::Scopes;
use crate::strings::literal;
use crate::syntax::{calls_named, unparen};
use crate::types::names_class;

/// `PosixFilePermissions.fromString("rwxrwxrwx")` and `file.setWritable(true, false)` let
/// every user of the machine change the file, and `setReadable(true, false)` or `r--r--r--`
/// with secrets in the file lets them read it (CWE-732). Permissions for the owner, and
/// the group where needed, are usually enough.
///
/// Reported are permission strings that give others write access, and `setWritable`,
/// `setReadable` and `setExecutable` with `true` and `ownerOnly` set to `false`.
pub(crate) struct WorldWritableFile(RuleInfo);

impl WorldWritableFile {
    pub(crate) fn new() -> Self {
        Self(info(
            "world-writable-file",
            Tier::Recommended,
            Level::Warning,
            &["security", "cwe-732"],
            "a file is given permissions that let every user of the machine change or read it",
        ))
    }
}

impl Default for WorldWritableFile {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for WorldWritableFile {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        for (expr, call) in calls_named(cx, &["fromString", "setWritable", "setReadable", "setExecutable"]) {
            if call.named("fromString")
                && call
                    .receiver
                    .is_some_and(|r| names_class(&scopes, r, "java.nio.file.attribute.PosixFilePermissions"))
            {
                let Some(arg) = call.arguments().next() else { continue };
                let Some(text) = literal(arg) else { continue };
                if text.len() == 9 && text.as_bytes()[7] == b'w' {
                    cx.report(arg, format!("`{text}` lets every user of the machine change the file"))
                        .note("drop the write permission for others")
                        .emit();
                }
                continue;
            }
            let setter =
                call.named("setWritable") || call.named("setReadable") || call.named("setExecutable");
            if !setter || call.arg_count() != 2 || call.receiver.is_none() {
                continue;
            }
            let mut args = call.arguments();
            let (Some(on), Some(owner_only)) = (args.next(), args.next()) else { continue };
            if keyword(on, TRUE_KW) && keyword(owner_only, FALSE_KW) {
                let name = String::from_utf8_lossy(call.name.text()).into_owned();
                cx.report(expr, format!("`{name}` with `ownerOnly` set to `false` applies to every user"))
                    .note("pass `true` to limit the permission to the owner")
                    .emit();
            }
        }
    }
}

fn keyword(expr: SyntaxNode<'_>, kind: SyntaxKind) -> bool {
    let expr = unparen(expr);
    expr.kind() == LITERAL && expr.first_token().is_some_and(|t| t.kind() == kind)
}
