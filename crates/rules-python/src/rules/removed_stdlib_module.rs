use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::{DOTTED_NAME, IMPORT_ALIAS, IMPORT_FROM_STMT, IMPORT_STMT, TRY_STMT};
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use super::info;

/// PEP 594 and PEP 632 removed old modules from the standard library: `asynchat`,
/// `asyncore`, `distutils`, `imp` and `smtpd` in Python 3.12, and `aifc`, `audioop`, `cgi`,
/// `cgitb`, `chunk`, `crypt`, `imghdr`, `lib2to3`, `mailcap`, `msilib`, `nis`, `nntplib`,
/// `ossaudiodev`, `pipes`, `sndhdr`, `spwd`, `sunau`, `telnetlib`, `uu` and `xdrlib` in
/// 3.13. Importing them raises `ModuleNotFoundError` on those versions. Imports inside a
/// `try` block, which usually have a fallback, stubs, and files in a directory of the same
/// name as the module, which keep their own copy of it, are not reported.
pub(crate) struct RemovedStdlibModule(RuleInfo);

impl RemovedStdlibModule {
    pub(crate) fn new() -> Self {
        Self(info(
            "removed-stdlib-module",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "a module that the standard library removed in Python 3.12 or 3.13 is imported",
        ))
    }
}

impl Default for RemovedStdlibModule {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for RemovedStdlibModule {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if crate::naming::is_stub(cx.path()) {
            return;
        }
        let mut found: Vec<(SyntaxNode<'_>, &str, &str)> = Vec::new();
        for kind in [IMPORT_STMT, IMPORT_FROM_STMT] {
            for stmt in cx.nodes_of(kind) {
                if stmt.ancestors().any(|a| a.kind() == TRY_STMT) {
                    continue;
                }
                let modules: Vec<SyntaxNode<'_>> = if kind == IMPORT_STMT {
                    stmt.children()
                        .filter(|a| a.kind() == IMPORT_ALIAS)
                        .filter_map(|a| a.child(DOTTED_NAME))
                        .collect()
                } else {
                    stmt.child(DOTTED_NAME).into_iter().collect()
                };
                for module in modules {
                    let Some(first) = module.first_token() else { continue };
                    if let Some(version) = removed_in(first.text()) {
                        let name = std::str::from_utf8(first.text()).unwrap_or("");
                        // A copy of the module kept in the project is imported under its name.
                        if cx.path().split('/').any(|dir| dir == name) {
                            continue;
                        }
                        found.push((module, name, version));
                    }
                }
            }
        }
        found.sort_by_key(|(n, _, _)| n.id());
        for (module, name, version) in found {
            cx.report(
                module,
                format!("the module `{name}` was removed from the standard library in Python {version}"),
            )
            .emit();
        }
    }
}

/// The Python version that removed a standard module, if it is one of those.
fn removed_in(name: &[u8]) -> Option<&'static str> {
    match name {
        b"asynchat" | b"asyncore" | b"distutils" | b"imp" | b"smtpd" => Some("3.12"),
        b"aifc" | b"audioop" | b"cgi" | b"cgitb" | b"chunk" | b"crypt" | b"imghdr" | b"lib2to3"
        | b"mailcap" | b"msilib" | b"nis" | b"nntplib" | b"ossaudiodev" | b"pipes" | b"sndhdr" | b"spwd"
        | b"sunau" | b"telnetlib" | b"uu" | b"xdrlib" => Some("3.13"),
        _ => None,
    }
}
