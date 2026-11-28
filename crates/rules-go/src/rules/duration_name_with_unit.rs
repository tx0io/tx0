use tx0_config::{Level, RuleInfo, Tier};
use tx0_go::kind::{FIELD_DECL, IDENT, PARAM_DECL, VAR_SPEC};
use tx0_rule::{Context, Rule};

use super::info;
use crate::scope::{self, Scopes};

/// `timeoutSecs time.Duration`: a `time.Duration` carries its unit, so a name that names a
/// unit as well suggests a plain number of seconds and invites `timeoutSecs * time.Second`,
/// which scales the value twice. The name says what the duration is for.
///
/// Reported are variables, parameters and fields declared with the type `time.Duration`
/// whose name ends in `Sec`, `Secs`, `Seconds`, `Ms`, `Msec`, `Millis`, `Minutes`, `Mins`,
/// `Hours` or `Nanos`, in any case.
pub(crate) struct DurationNameWithUnit(RuleInfo);

impl DurationNameWithUnit {
    pub(crate) fn new() -> Self {
        Self(info(
            "duration-name-with-unit",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "a `time.Duration` is named after a unit, which suggests a plain number",
        ))
    }
}

impl Default for DurationNameWithUnit {
    fn default() -> Self {
        Self::new()
    }
}

const UNITS: [&[u8]; 10] =
    [b"sec", b"secs", b"seconds", b"ms", b"msec", b"millis", b"minutes", b"mins", b"hours", b"nanos"];

impl Rule for DurationNameWithUnit {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !scope::imports(cx.tree(), b"time") || !cx.text().contains("Duration") {
            return;
        }
        let scopes = Scopes::of(cx);
        let mut found = Vec::new();
        for kind in [VAR_SPEC, PARAM_DECL, FIELD_DECL] {
            for decl in cx.nodes_of(kind) {
                let Some(ty) = decl.children().find(|c| c.kind() == tx0_go::kind::TYPE_NAME) else {
                    continue;
                };
                if scopes.imported(ty) != Some((b"time", b"Duration")) {
                    continue;
                }
                for name in decl.child_tokens().filter(|t| t.kind() == IDENT) {
                    let lower = name.text().to_ascii_lowercase();
                    let unit = UNITS.iter().find(|u| lower.ends_with(u) && lower.len() > u.len());
                    // The unit must start a word: `timeoutMs`, `timeout_ms`.
                    let starts_word = unit.is_some_and(|u| {
                        let at = name.text().len() - u.len();
                        name.text()[at].is_ascii_uppercase() || name.text()[at - 1] == b'_'
                    });
                    if starts_word {
                        found.push((decl, name));
                    }
                }
            }
        }
        found.sort_by_key(|(_, name)| name.text_range().start);
        for (decl, name) in found {
            let range = name.text_range();
            cx.report_span(
                tx0_diagnostics::Span::new(range.start, range.end),
                crate::symbol(decl),
                format!(
                    "`{}` names a unit, but a duration has its own",
                    String::from_utf8_lossy(name.text())
                ),
            )
            .emit();
        }
    }
}
