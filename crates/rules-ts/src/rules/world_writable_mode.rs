use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;

use super::{calls, info};
use crate::syntax::{Constant, constant, number_digits, unparen};

/// A file or directory that every user of the machine may write can be replaced or
/// changed by any of them, which turns a local account into control over what the program
/// reads or runs.
///
/// Reported are the modes given to Node's `chmod`, `fchmod`, `lchmod`, `mkdir`, `open`,
/// `writeFile` and `appendFile`, and their synchronous and promise forms, when the mode is
/// a literal number or octal string that grants write access to others, as `0o777` or
/// `"666"`; and `process.umask(0)`, which lets every file created afterwards be written by
/// everyone.
pub(crate) struct WorldWritableMode(RuleInfo);

impl WorldWritableMode {
    pub(crate) fn new() -> Self {
        Self(info(
            "world-writable-mode",
            Tier::Recommended,
            Level::Warning,
            &["security", "cwe-732"],
            "a file mode lets any user of the machine modify the file",
        ))
    }
}

impl Default for WorldWritableMode {
    fn default() -> Self {
        Self::new()
    }
}

/// The functions and the position of their mode argument; for `mkdir`, `writeFile` and
/// `appendFile` the mode can also be the `mode` option.
const MODE_AT: [(&str, usize); 14] = [
    ("chmod", 1),
    ("chmodSync", 1),
    ("fchmod", 1),
    ("fchmodSync", 1),
    ("lchmod", 1),
    ("lchmodSync", 1),
    ("mkdir", 1),
    ("mkdirSync", 1),
    ("open", 2),
    ("openSync", 2),
    ("writeFile", 2),
    ("writeFileSync", 2),
    ("appendFile", 2),
    ("appendFileSync", 2),
];

impl Rule for WorldWritableMode {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[tx0_ts::kind::CALL_EXPR, tx0_ts::kind::NEW_EXPR])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let names: Vec<&str> = MODE_AT.iter().map(|(n, _)| *n).chain(["umask"]).collect();
        for call in calls::named(cx, &names) {
            let Some(name) = calls::name(call) else { continue };
            let args = calls::args(call);
            if name == b"umask" {
                let on_process =
                    calls::receiver(call).and_then(calls::path).is_some_and(|p| p == [b"process"]);
                if on_process && args.first().and_then(|a| mode(*a)) == Some(0) {
                    cx.report(call, "`umask(0)` lets everyone write the files created afterwards").emit();
                }
                continue;
            }
            if calls::receiver(call).is_none() {
                continue;
            }
            let Some(&(_, at)) = MODE_AT.iter().find(|(n, _)| n.as_bytes() == name) else { continue };
            let Some(arg) = args.get(at).copied() else { continue };
            let value = calls::property(arg, "mode").unwrap_or(arg);
            if mode(value).is_some_and(|m| m & 0o002 != 0) {
                cx.report(value, "this mode lets every user write the file").emit();
            }
        }
    }
}

/// A file mode written as a number literal or as a string of octal digits.
fn mode(expr: SyntaxNode<'_>) -> Option<u32> {
    let expr = unparen(expr);
    match constant(expr)? {
        Constant::Number(_) => {
            let (digits, radix) = number_digits(expr.first_token()?.text());
            u32::from_str_radix(&digits, radix).ok().filter(|m| *m <= 0o7777)
        }
        Constant::String(s) if !s.is_empty() && s.len() <= 4 => u32::from_str_radix(&s, 8).ok(),
        _ => None,
    }
}
