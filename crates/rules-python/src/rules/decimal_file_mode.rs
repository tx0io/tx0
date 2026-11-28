use tx0_config::{Level, RuleInfo, Tier};
use tx0_diagnostics::Applicability;
use tx0_python::kind::{INT, LITERAL};
use tx0_rule::{Context, Rule, replace};

use super::info;
use crate::api::{Args, calls_named};
use crate::syntax::unparen;

/// `os.chmod(path, 644)`: permission bits are written in octal, and `644` without the
/// `0o` prefix is the decimal number 644, which is `0o1204` and sets the sticky bit and
/// odd permissions instead of `rw-r--r--`.
///
/// Reported are decimal literals of three or four digits from 0 to 7, other than 0, given
/// as the mode to `os.chmod`, `os.fchmod`, `os.lchmod`, `os.mkdir`, `os.makedirs` and
/// `os.umask`. The fix adds the prefix and is safe: a mode that is meant in decimal is
/// not written with digits that only look octal.
pub(crate) struct DecimalFileMode(RuleInfo);

impl DecimalFileMode {
    pub(crate) fn new() -> Self {
        Self(info(
            "decimal-file-mode",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "file permissions are written in decimal where octal was meant",
        ))
    }
}

impl Default for DecimalFileMode {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for DecimalFileMode {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut scopes = None;
        let names = ["os.chmod", "os.fchmod", "os.lchmod", "os.mkdir", "os.makedirs", "os.umask"];
        for (call, name) in calls_named(cx, &mut scopes, &names) {
            let Some(args) = Args::of(call) else { continue };
            let position = usize::from(name != "os.umask");
            let Some(mode) = args.get(position, "mode").map(unparen) else { continue };
            if mode.kind() != LITERAL {
                continue;
            }
            let Some(token) = mode.first_token().filter(|t| t.kind() == INT) else { continue };
            let digits = token.text();
            let looks_octal = (3..=4).contains(&digits.len())
                && digits.iter().all(|d| (b'0'..=b'7').contains(d))
                && digits[0] != b'0';
            if !looks_octal {
                continue;
            }
            let text = String::from_utf8_lossy(digits).into_owned();
            cx.report(mode, format!("`{text}` is a decimal number here; permissions are written `0o{text}`"))
                .fix(
                    Applicability::Safe,
                    format!("write `0o{text}`"),
                    vec![replace(mode, format!("0o{text}"))],
                )
                .emit();
        }
    }
}
