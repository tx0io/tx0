use tx0_config::{Level, RuleInfo, Tier};
use tx0_diagnostics::Applicability;
use tx0_go::kind::{CALL_EXPR, INT, LITERAL};
use tx0_rule::{Context, Rule, Triggers, replace};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::scope::{self, Scopes};
use crate::syntax::{arguments, called, unparen};

/// `os.WriteFile(path, data, 644)`: permission bits are read as octal by convention, but a
/// literal without a leading `0` or `0o` is decimal, so `644` is the mode `0o1204`: no
/// read bit for the owner, the sticky bit set, and write for others.
///
/// The mode must be a decimal integer literal of three or four digits that are all octal
/// digits, given as the mode of `os.Chmod`, `os.Mkdir`, `os.MkdirAll`, `os.WriteFile`,
/// `os.OpenFile`, `ioutil.WriteFile`, or converted with `os.FileMode` or `fs.FileMode`,
/// resolved through the imports. Decimal values that are the usual modes written in
/// decimal, such as `420` for `0o644` or `493` for `0o755`, are left alone. The fix adds
/// the `0o` prefix, which changes the mode, so it is unsafe.
pub(crate) struct DecimalFileMode(RuleInfo);

impl DecimalFileMode {
    pub(crate) fn new() -> Self {
        Self(info(
            "decimal-file-mode",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "a file mode is written as a decimal number that reads like octal, such as `644`",
        ))
    }
}

impl Default for DecimalFileMode {
    fn default() -> Self {
        Self::new()
    }
}

/// The functions that take a mode, with the position of the mode.
const MODES: [(&[u8], &[u8], usize); 8] = [
    (b"os", b"Chmod", 1),
    (b"os", b"Mkdir", 1),
    (b"os", b"MkdirAll", 1),
    (b"os", b"WriteFile", 2),
    (b"os", b"OpenFile", 2),
    (b"io/ioutil", b"WriteFile", 2),
    (b"os", b"FileMode", 0),
    (b"io/fs", b"FileMode", 0),
];

/// Usual modes written in decimal on purpose.
const DECIMAL_MODES: [&[u8]; 9] = [b"420", b"493", b"384", b"511", b"438", b"448", b"292", b"416", b"488"];

impl Rule for DecimalFileMode {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[CALL_EXPR]).imports(&["os", "io/ioutil", "io/fs"])
    }

    fn project_file(&self) -> Option<tx0_rule::ProjectFile> {
        Some(crate::version::GO_MOD)
    }

    fn check(&self, cx: &mut Context<'_>) {
        let tree = cx.tree();
        if !scope::imports(tree, b"os")
            && !scope::imports(tree, b"io/ioutil")
            && !scope::imports(tree, b"io/fs")
        {
            return;
        }
        let scopes = Scopes::of(cx);
        // The `0o` prefix came with Go 1.13; before, a leading `0` makes a number octal.
        let prefix = if crate::version::at_least(cx, 13) { "0o" } else { "0" };
        for call in cx.nodes_of(CALL_EXPR) {
            let Some((package, function)) = called(&scopes, call) else { continue };
            let Some(&(_, _, at)) = MODES.iter().find(|(p, f, _)| *p == package && *f == function) else {
                continue;
            };
            let args = arguments(call);
            let Some(mode) = args.get(at).copied().map(unparen) else { continue };
            let Some(digits) = decimal(mode) else { continue };
            let shown = String::from_utf8_lossy(digits).into_owned();
            cx.report(mode, format!("the mode `{shown}` is decimal, which is {:#o} in octal", parse(digits)))
                .note(format!("write `{prefix}{shown}` for the octal mode"))
                .fix(
                    Applicability::Unsafe,
                    "read the digits as octal",
                    vec![replace(mode, format!("{prefix}{shown}"))],
                )
                .emit();
        }
    }
}

/// The digits of a decimal literal of three or four octal digits that is not a usual mode
/// written in decimal.
fn decimal(mode: SyntaxNode<'_>) -> Option<&[u8]> {
    if mode.kind() != LITERAL {
        return None;
    }
    let digits = mode.first_token().filter(|t| t.kind() == INT)?.text();
    let octal = digits.iter().all(|d| (b'0'..=b'7').contains(d));
    let fits = (3..=4).contains(&digits.len()) && digits[0] != b'0';
    (octal && fits && !DECIMAL_MODES.contains(&digits)).then_some(digits)
}

fn parse(digits: &[u8]) -> u32 {
    digits.iter().fold(0, |n, d| n * 10 + u32::from(d - b'0'))
}
