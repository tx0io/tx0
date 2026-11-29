use tx0_config::{Level, RuleInfo, Tier};
use tx0_go::kind::EXPR_STMT;
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use crate::scope::Scopes;
use crate::syntax::{called, statement_call};

/// `strings.TrimSpace(s)` as a statement: the function returns a new value and changes
/// nothing else, so a call whose result is not used does nothing at all. The value was
/// usually meant to be assigned, as in `s = strings.TrimSpace(s)`.
///
/// The function must be one of a list of functions of the standard library that have no
/// effects: every function of `strings`, `bytes`, `strconv`, `unicode`, `unicode/utf8`
/// other than `EncodeRune`, which writes into its argument, `path`, `math` and
/// `math/bits`, the functions of `path/filepath` other than `Walk` and
/// `WalkDir`, which call back, the formatting functions of `fmt` that return a string or
/// an error, and a few of `errors`, `time`, `net/url`, `html`, `reflect` and `sort`. The
/// package is resolved through the imports of the file. Only expression statements are
/// reported; a `defer` or `go` of such a call is odd but may be deliberate.
pub(crate) struct DiscardedResult(RuleInfo);

impl DiscardedResult {
    pub(crate) fn new() -> Self {
        Self(info(
            "discarded-result",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "a function that only computes a value is called and its value is thrown away",
        ))
    }
}

impl Default for DiscardedResult {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for DiscardedResult {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[EXPR_STMT])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        for stmt in cx.nodes_of(EXPR_STMT) {
            let Some(call) = statement_call(stmt) else { continue };
            let Some((package, function)) = called(&scopes, call) else { continue };
            if !without_effects(package, function) {
                continue;
            }
            let function = format!(
                "{}.{}",
                String::from_utf8_lossy(package.rsplit(|&b| b == b'/').next().unwrap_or(package)),
                String::from_utf8_lossy(function)
            );
            cx.report(call, format!("the result of `{function}` is not used"))
                .note(format!("`{function}` returns a new value and changes nothing else"))
                .emit();
        }
    }
}

/// Packages all of whose functions only compute a value from their arguments.
const PURE_PACKAGES: [&str; 8] =
    ["bytes", "math", "math/bits", "path", "strconv", "strings", "unicode", "unicode/utf8"];

/// Functions of other packages that only compute a value, by package.
const PURE_FUNCTIONS: [(&str, &[&str]); 8] = [
    ("errors", &["Is", "Join", "New", "Unwrap"]),
    ("fmt", &["Append", "Appendf", "Appendln", "Errorf", "Sprint", "Sprintf", "Sprintln"]),
    ("html", &["EscapeString", "UnescapeString"]),
    (
        "net/url",
        &["JoinPath", "Parse", "ParseQuery", "PathEscape", "PathUnescape", "QueryEscape", "QueryUnescape"],
    ),
    ("reflect", &["DeepEqual", "TypeOf", "ValueOf"]),
    ("regexp", &["MatchString", "QuoteMeta"]),
    ("sort", &["IntsAreSorted", "SearchFloat64s", "SearchInts", "SearchStrings", "StringsAreSorted"]),
    (
        "time",
        &[
            "Date",
            "Now",
            "Parse",
            "ParseDuration",
            "ParseInLocation",
            "Since",
            "Unix",
            "UnixMicro",
            "UnixMilli",
            "Until",
        ],
    ),
];

fn without_effects(package: &[u8], function: &[u8]) -> bool {
    let package = String::from_utf8_lossy(package);
    let function = String::from_utf8_lossy(function);
    if !function.starts_with(|c: char| c.is_ascii_uppercase()) {
        return false;
    }
    if PURE_PACKAGES.contains(&&*package) {
        // The one function of these packages that writes into its argument.
        return !(package == "unicode/utf8" && function == "EncodeRune");
    }
    if package == "path/filepath" {
        return function != "Walk" && function != "WalkDir";
    }
    PURE_FUNCTIONS.iter().any(|(p, functions)| *p == package && functions.contains(&&*function))
}
