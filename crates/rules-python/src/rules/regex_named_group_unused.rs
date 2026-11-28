use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use crate::regex::patterns;
use crate::regex_tree::{Group, Node, parse};

use super::info;

/// `(?P<year>\d{4})` names the group so that code can ask for `m.group("year")` or
/// `m["year"]`. When the name appears nowhere else in the file, and the match is not read
/// with `groupdict()`, the name only adds noise, or the code reads the group by number and
/// breaks when groups are added.
pub(crate) struct RegexNamedGroupUnused(RuleInfo);

impl RegexNamedGroupUnused {
    pub(crate) fn new() -> Self {
        Self(info(
            "regex-named-group-unused",
            Tier::Strict,
            Level::Note,
            &["maintainability"],
            "a pattern names a group that the file never refers to by that name",
        ))
    }
}

impl Default for RegexNamedGroupUnused {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for RegexNamedGroupUnused {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("(?P<") && !cx.text().contains("(?<") {
            return;
        }
        if cx.text().contains("groupdict") || cx.text().contains("**") {
            return;
        }
        for pattern in patterns(cx) {
            if pattern.verbose {
                continue;
            }
            let Some(tree) = parse(&pattern.value) else { continue };
            for node in tree.walk() {
                let Node::Group(Group::Named(name), _) = node else { continue };
                let quoted = [
                    format!("\"{name}\""),
                    format!("'{name}'"),
                    format!("P={name})"),
                    format!("\\g<{name}>"),
                ];
                if !quoted.iter().any(|q| cx.text().contains(q.as_str())) {
                    cx.report(pattern.literal, format!("the group name `{name}` is never used")).emit();
                    break;
                }
            }
        }
    }
}
