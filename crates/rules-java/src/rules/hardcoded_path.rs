use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use tx0_java::kind::{LITERAL, STRING_LITERAL};

/// A path such as `/home/build/data` or `C:\data` only exists on the machine it was
/// written on. Read from configuration or built from a base directory, it can follow the
/// program to other machines.
///
/// Reported is a string literal that is a `file:` URI, an absolute path under one of
/// `/home`, `/Users`, `/usr`, `/opt`, `/var`, `/etc` or `/srv`, or a path that starts with
/// a drive letter.
pub(crate) struct HardcodedPath(RuleInfo);

impl HardcodedPath {
    pub(crate) fn new() -> Self {
        Self(info(
            "hardcoded-path",
            Tier::Strict,
            Level::Warning,
            &["maintainability"],
            "an absolute file system path or `file:` URI is written into the code",
        ))
    }
}

impl Default for HardcodedPath {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for HardcodedPath {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut found = Vec::new();
        for literal in cx.nodes_of(LITERAL) {
            let Some(token) = literal.first_token().filter(|t| t.kind() == STRING_LITERAL) else { continue };
            let text = token.text();
            let Some(inner) = text.strip_prefix(b"\"").and_then(|t| t.strip_suffix(b"\"")) else { continue };
            if absolute_path(inner) {
                found.push(literal);
            }
        }
        for literal in found {
            cx.report(literal, "this path only exists on some machines").emit();
        }
    }
}

/// Whether the text of a literal is an absolute path or a file URI.
fn absolute_path(text: &[u8]) -> bool {
    if text.starts_with(b"file:/") {
        return true;
    }
    let roots: [&[u8]; 7] = [b"/home/", b"/Users/", b"/usr/", b"/opt/", b"/var/", b"/etc/", b"/srv/"];
    if roots.iter().any(|r| text.starts_with(r) && text.len() > r.len()) && !text.contains(&b' ') {
        return true;
    }
    text.len() > 3 && text[0].is_ascii_alphabetic() && text[1] == b':' && text[2] == b'\\' && text[3] == b'\\'
}
