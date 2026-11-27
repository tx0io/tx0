use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::api::{Args, calls_named, qualified};
use crate::regex::{check, replacement_problem};
use crate::scope::Scopes;
use crate::syntax::{string_value, unparen};

/// `re.compile("(\d+")`, `re.sub(r"(\w+)", r"\2", text)`: a pattern written as a literal
/// that `re` refuses raises `re.error` every time the line runs, and so does a
/// replacement that refers to a group the pattern does not have.
///
/// Checked are literal patterns given to the functions of `re`, for unbalanced
/// parentheses, unclosed classes, repeats of nothing, backward ranges, unknown escapes
/// and group syntax, duplicate or undefined group names and references to missing
/// groups, and literal replacements of `re.sub` and `re.subn`. Patterns in verbose mode,
/// and calls whose flags are not plain `re` constants, are left alone.
pub(crate) struct InvalidRegex(RuleInfo);

impl InvalidRegex {
    pub(crate) fn new() -> Self {
        Self(info(
            "invalid-regex",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "a literal regular expression or replacement is one that `re` refuses",
        ))
    }
}

impl Default for InvalidRegex {
    fn default() -> Self {
        Self::new()
    }
}

/// The functions of `re` that take a pattern first, and the position of their flags.
pub(crate) const FUNCTIONS: &[(&str, usize)] = &[
    ("re.compile", 1),
    ("re.search", 2),
    ("re.match", 2),
    ("re.fullmatch", 2),
    ("re.findall", 2),
    ("re.finditer", 2),
    ("re.split", 3),
    ("re.sub", 4),
    ("re.subn", 4),
];

/// Whether the flags of a call could turn on verbose mode, or are not known.
fn flags_unknown(scopes: &Scopes<'_>, flags: SyntaxNode<'_>) -> bool {
    let flags = unparen(flags);
    if flags.kind() == tx0_python::kind::BINARY_EXPR {
        return flags.children().any(|f| flags_unknown(scopes, f));
    }
    match qualified(scopes, flags) {
        Some(name) => {
            let short = name.strip_prefix("re.").unwrap_or("?");
            let short = short.strip_prefix("RegexFlag.").unwrap_or(short);
            !matches!(
                short,
                "I" | "IGNORECASE"
                    | "M"
                    | "MULTILINE"
                    | "S"
                    | "DOTALL"
                    | "A"
                    | "ASCII"
                    | "U"
                    | "UNICODE"
                    | "L"
                    | "LOCALE"
            )
        }
        None => !(flags.kind() == tx0_python::kind::LITERAL && flags.text() == b"0"),
    }
}

impl Rule for InvalidRegex {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let names: Vec<&str> = FUNCTIONS.iter().map(|f| f.0).collect();
        let mut scopes = None;
        for (call, name) in calls_named(cx, &mut scopes, &names) {
            let Some(&(_, flags_at)) = FUNCTIONS.iter().find(|f| f.0 == name) else { continue };
            let Some(args) = Args::of(call) else { continue };
            let Some(scopes) = scopes.as_ref() else { continue };
            if args.unpacked || args.get(flags_at, "flags").is_some_and(|f| flags_unknown(scopes, f)) {
                continue;
            }
            let Some(pattern_node) = args.get(0, "pattern").map(unparen) else { continue };
            let Some(pattern) = string_value(pattern_node) else { continue };
            let Ok(text) = String::from_utf8(pattern.value) else { continue };
            let groups = match check(&text, pattern.bytes) {
                Ok(Some(groups)) => groups,
                Ok(None) => continue,
                Err(why) => {
                    cx.report(pattern_node, format!("`re` refuses this pattern: {why}")).emit();
                    continue;
                }
            };
            if name != "re.sub" && name != "re.subn" {
                continue;
            }
            let Some(replacement_node) = args.get(1, "repl").map(unparen) else { continue };
            let Some(replacement) = string_value(replacement_node) else { continue };
            let Ok(replacement) = String::from_utf8(replacement.value) else { continue };
            if let Some(why) = replacement_problem(&replacement, &groups) {
                cx.report(replacement_node, format!("`re` refuses this replacement: {why}")).emit();
            }
        }
    }
}
