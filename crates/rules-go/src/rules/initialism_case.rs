use tx0_config::{Level, RuleInfo, Tier};
use tx0_go::kind::{CONST_SPEC, FUNC_DECL, IDENT, TYPE_SPEC, VAR_SPEC};
use tx0_rule::{Context, Rule};

use super::info;

/// `userId`, `parseUrl` or `HttpClient`: Go writes initialisms in a single case, as
/// `userID`, `parseURL` and `HTTPClient`, which the standard library follows throughout,
/// so mixed forms stand out next to it and make names harder to guess.
///
/// Reported are names of functions, types, constants and variables declared in the file
/// that contain `Id`, `Url`, `Uri`, `Http`, `Https`, `Json`, `Xml`, `Html`, `Sql`, `Api`,
/// `Uuid`, `Ip`, `Tcp`, `Udp`, `Tls`, `Ssh` or `Cpu` as a word of their own: after a
/// lower-case letter and followed by an upper-case letter, a digit or the end.
pub(crate) struct InitialismCase(RuleInfo);

impl InitialismCase {
    pub(crate) fn new() -> Self {
        Self(info(
            "initialism-case",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "an initialism in a name is written in mixed case, as `Id` instead of `ID`",
        ))
    }
}

impl Default for InitialismCase {
    fn default() -> Self {
        Self::new()
    }
}

const INITIALISMS: [&[u8]; 18] = [
    b"Id", b"Url", b"Uri", b"Http", b"Https", b"Json", b"Xml", b"Html", b"Sql", b"Api", b"Uuid", b"Ip",
    b"Tcp", b"Udp", b"Tls", b"Ssh", b"Cpu", b"Dns",
];

/// The initialism written in mixed case that a name contains, if any.
fn mixed(name: &[u8]) -> Option<&'static [u8]> {
    for word in INITIALISMS {
        let mut from = 0;
        while let Some(at) = name[from..].windows(word.len()).position(|w| w == word).map(|p| p + from) {
            let before = at > 0 && name[at - 1].is_ascii_lowercase();
            let next = name.get(at + word.len());
            let after = next.is_none_or(|b| b.is_ascii_uppercase() || b.is_ascii_digit());
            if before && after {
                return Some(word);
            }
            from = at + 1;
        }
    }
    None
}

impl Rule for InitialismCase {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut found = Vec::new();
        for kind in [FUNC_DECL, TYPE_SPEC, CONST_SPEC, VAR_SPEC] {
            for decl in cx.nodes_of(kind) {
                for name in decl.child_tokens().filter(|t| t.kind() == IDENT) {
                    if let Some(word) = mixed(name.text()) {
                        found.push((decl, name, word));
                    }
                }
            }
        }
        found.sort_by_key(|(_, name, _)| name.text_range().start);
        for (decl, name, word) in found {
            let range = name.text_range();
            let upper = String::from_utf8_lossy(word).to_ascii_uppercase();
            cx.report_span(
                tx0_diagnostics::Span::new(range.start, range.end),
                crate::symbol(decl),
                format!(
                    "`{}` writes `{}` in mixed case; Go writes `{upper}`",
                    String::from_utf8_lossy(name.text()),
                    String::from_utf8_lossy(word)
                ),
            )
            .emit();
        }
    }
}
