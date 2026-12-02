use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, ProjectFile, Rule};

use super::info;
use tx0_diagnostics::Applicability;
use tx0_rule::replace;

use super::support::{calls_named, news_of, string_value};

/// `Charset.forName("UTF-8")` looks up a charset that every JVM has, and `getBytes("UTF-8")`
/// makes the caller handle an `UnsupportedEncodingException` that cannot happen.
/// `StandardCharsets.UTF_8` is the charset itself.
///
/// Reported is `Charset.forName`, `getBytes` or `new String(bytes, name)` with the name of
/// one of the six standard charsets. The fix for `Charset.forName` writes the constant.
///
/// Not reported where the build file names a Java before 7.
pub(crate) struct CharsetByName(RuleInfo);

impl CharsetByName {
    pub(crate) fn new() -> Self {
        Self(info(
            "charset-by-name",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "a standard charset is looked up by its name, where a constant of `StandardCharsets` names it without a lookup or a checked exception",
        ))
    }
}

impl Default for CharsetByName {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for CharsetByName {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn project_file(&self) -> Option<ProjectFile> {
        Some(crate::version::BUILD_FILE)
    }

    fn check(&self, cx: &mut Context<'_>) {
        if crate::version::before(cx, 7) {
            return;
        }
        let constant = |name: &str| -> Option<&'static str> {
            Some(match name.to_ascii_uppercase().replace('_', "-").as_str() {
                "UTF-8" | "UTF8" => "UTF_8",
                "US-ASCII" | "ASCII" => "US_ASCII",
                "ISO-8859-1" | "ISO8859-1" | "LATIN1" => "ISO_8859_1",
                "UTF-16" | "UTF16" => "UTF_16",
                "UTF-16BE" => "UTF_16BE",
                "UTF-16LE" => "UTF_16LE",
                _ => return None,
            })
        };
        let mut found = Vec::new();
        for (node, call) in calls_named(cx, &["forName", "getBytes"]) {
            if call.arg_count() != 1 {
                continue;
            }
            let Some(name) = call.arguments().next().and_then(string_value) else { continue };
            let Some(standard) = constant(&name) else { continue };
            if call.named("forName") && call.receiver.is_some_and(|r| r.text() == b"Charset") {
                found.push((node, standard, true));
            } else if call.named("getBytes") && call.receiver.is_some() {
                found.push((node, standard, false));
            }
        }
        for expr in news_of(cx, &["String"]) {
            let Some(args) = expr.child(tx0_java::kind::ARG_LIST) else { continue };
            let Some(name) = args.children().last().and_then(string_value) else { continue };
            if let Some(standard) = constant(&name).filter(|_| args.children().count() >= 2) {
                found.push((expr, standard, false));
            }
        }
        found.sort_by_key(|(n, ..)| n.id());
        for (node, standard, fixable) in found {
            let message = format!("`StandardCharsets.{standard}` names this charset without a lookup");
            if fixable {
                let text = format!("java.nio.charset.StandardCharsets.{standard}");
                cx.report(node, message)
                    .fix(Applicability::Safe, "use the constant", vec![replace(node, text)])
                    .emit();
            } else {
                cx.report(node, message).emit();
            }
        }
    }
}
