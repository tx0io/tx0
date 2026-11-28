use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_ts::kind::CALL_EXPR;

use super::info;
use crate::regex::{Kind, parse, walk};
use crate::syntax::{arguments, callee_name, string_constant};

/// In the replacement string of `replace` and `replaceAll`, `$1` to `$99` insert the text of
/// a capturing group and `$<name>` that of a named group. A reference to a group the
/// pattern does not have is inserted literally, as `$2`, or as nothing for a missing name.
///
/// Reported are `replace` and `replaceAll` calls with a regular expression literal and a
/// string literal replacement that refers to a group number above the number of capturing
/// groups, or to a name the pattern does not define.
pub(crate) struct ReplacementGroupMissing(RuleInfo);

impl ReplacementGroupMissing {
    pub(crate) fn new() -> Self {
        Self(info(
            "replacement-group-missing",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "a replacement string refers to a group, as `$2`, that the pattern does not have",
        ))
    }
}

impl Default for ReplacementGroupMissing {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ReplacementGroupMissing {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("replace") || !cx.text().contains('$') {
            return;
        }
        for call in cx.nodes_of(CALL_EXPR) {
            if !matches!(callee_name(call), Some("replace" | "replaceAll")) {
                continue;
            }
            let args = arguments(call);
            let (Some(pattern), Some(replacement)) = (
                args.first().and_then(|a| crate::regex::literal(*a)),
                args.get(1).and_then(|a| string_constant(*a)),
            ) else {
                continue;
            };
            let unicode = pattern.flags.contains('u') || pattern.flags.contains('v');
            let Some(parsed) = parse(pattern.pattern, unicode) else { continue };
            let mut nodes = Vec::new();
            walk(&parsed, &mut nodes);
            let groups =
                nodes.iter().filter(|n| matches!(n.kind, Kind::Group { capturing: true, .. })).count();
            let names: Vec<&str> = pattern
                .pattern
                .match_indices("(?<")
                .filter_map(|(i, _)| {
                    let rest = &pattern.pattern[i + 3..];
                    (!rest.starts_with('=') && !rest.starts_with('!'))
                        .then(|| rest.split('>').next())
                        .flatten()
                })
                .collect();
            let bytes = replacement.as_bytes();
            let mut i = 0;
            let mut problem = None;
            while i + 1 < bytes.len() {
                if bytes[i] == b'$' {
                    if bytes[i + 1] == b'$' {
                        i += 2;
                        continue;
                    }
                    if bytes[i + 1].is_ascii_digit() {
                        let digit = usize::from(bytes[i + 1] - b'0');
                        if digit > groups && digit > 0 {
                            problem =
                                Some(format!("`${digit}` refers to a group that the pattern does not have"));
                        }
                    } else if bytes[i + 1] == b'<' && !names.is_empty() {
                        let name: String = replacement[i + 2..].chars().take_while(|c| *c != '>').collect();
                        if !names.contains(&name.as_str()) {
                            problem = Some(format!(
                                "`$<{name}>` refers to a group that the pattern does not define"
                            ));
                        }
                    }
                }
                i += 1;
            }
            if let Some(message) = problem {
                cx.report(call, message).emit();
            }
        }
    }
}
