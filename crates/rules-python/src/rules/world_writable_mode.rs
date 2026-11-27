use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::{BINARY_EXPR, INT, LITERAL, PIPE};
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::api::{Args, calls_named, qualified};
use crate::scope::Scopes;
use crate::syntax::unparen;

/// `os.chmod(path, 0o777)`: a file or directory that every user may write can be changed
/// or replaced by any other account on the machine (CWE-732).
///
/// The mode must be an integer literal, or `stat` constants joined with `|`, whose bits
/// let others write: `0o002`, `S_IWOTH` or `S_IRWXO`.
pub(crate) struct WorldWritableMode(RuleInfo);

impl WorldWritableMode {
    pub(crate) fn new() -> Self {
        Self(info(
            "world-writable-mode",
            Tier::Recommended,
            Level::Warning,
            &["security", "cwe-732"],
            "a file's permissions let every user write it",
        ))
    }
}

impl Default for WorldWritableMode {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for WorldWritableMode {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut scopes = None;
        for (call, name) in calls_named(cx, &mut scopes, &["os.chmod", "os.fchmod", "os.lchmod"]) {
            let Some(args) = Args::of(call) else { continue };
            let Some(mode) = args.get(1, "mode") else { continue };
            let Some(scopes) = scopes.as_ref() else { continue };
            if mode_bits(scopes, mode).is_some_and(|bits| bits & 0o002 != 0) {
                cx.report(mode, format!("`{name}` lets every user write the file"))
                    .note("leave the write bit for others off")
                    .emit();
            }
        }
    }
}

/// The value of an integer literal, or of `stat` constants and literals joined with `|`.
pub(crate) fn mode_bits(scopes: &Scopes<'_>, mode: SyntaxNode<'_>) -> Option<u32> {
    let mode = unparen(mode);
    if mode.kind() == LITERAL {
        return int_value(mode);
    }
    if mode.kind() == BINARY_EXPR && mode.child_token(PIPE).is_some() {
        let mut parts = mode.children();
        let (a, b) = (parts.next()?, parts.next()?);
        return Some(mode_bits(scopes, a)? | mode_bits(scopes, b)?);
    }
    let name = qualified(scopes, mode)?;
    Some(match name.strip_prefix("stat.")? {
        "S_IRWXU" => 0o700,
        "S_IRUSR" => 0o400,
        "S_IWUSR" => 0o200,
        "S_IXUSR" => 0o100,
        "S_IRWXG" => 0o070,
        "S_IRGRP" => 0o040,
        "S_IWGRP" => 0o020,
        "S_IXGRP" => 0o010,
        "S_IRWXO" => 0o007,
        "S_IROTH" => 0o004,
        "S_IWOTH" => 0o002,
        "S_IXOTH" => 0o001,
        _ => return None,
    })
}

/// The value of an integer literal in any base.
pub(crate) fn int_value(literal: SyntaxNode<'_>) -> Option<u32> {
    let token = literal.first_token().filter(|t| t.kind() == INT)?;
    let text: String = String::from_utf8_lossy(token.text()).replace('_', "").to_ascii_lowercase();
    let (digits, radix) = if let Some(rest) = text.strip_prefix("0o") {
        (rest, 8)
    } else if let Some(rest) = text.strip_prefix("0x") {
        (rest, 16)
    } else if let Some(rest) = text.strip_prefix("0b") {
        (rest, 2)
    } else {
        (text.as_str(), 10)
    };
    u32::from_str_radix(digits, radix).ok()
}
