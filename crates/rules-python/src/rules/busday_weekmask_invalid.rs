use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::{LIST_EXPR, STRING_LIT};
use tx0_rule::{Context, Rule};

use crate::api::{Args, calls_named};
use crate::syntax::{string_value, unparen};

use super::info;

/// The week mask of `numpy.busday_count`, `busday_offset`, `is_busday` and `busdaycalendar` is
/// seven `0`/`1` flags from Monday to Sunday, a list of seven values, or day abbreviations
/// such as `"Mon Tue Wed"`. Any other literal makes the call raise `ValueError`.
pub(crate) struct BusdayWeekmaskInvalid(RuleInfo);

impl BusdayWeekmaskInvalid {
    pub(crate) fn new() -> Self {
        Self(info(
            "busday-weekmask-invalid",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "a NumPy business-day function is given a week mask that is not seven days long or names an unknown day",
        ))
    }
}

impl Default for BusdayWeekmaskInvalid {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for BusdayWeekmaskInvalid {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("weekmask") {
            return;
        }
        let functions = [
            ("numpy.busdaycalendar", 0),
            ("numpy.is_busday", 1),
            ("numpy.busday_count", 2),
            ("numpy.busday_offset", 3),
        ];
        let names: Vec<&str> = functions.iter().map(|f| f.0).collect();
        let mut scopes = None;
        for (call, name) in calls_named(cx, &mut scopes, &names) {
            let Some(&(_, at)) = functions.iter().find(|f| f.0 == name) else { continue };
            let Some(args) = Args::of(call) else { continue };
            let Some(mask) = args.get(at, "weekmask").map(unparen) else { continue };
            let valid = if mask.kind() == STRING_LIT {
                match string_value(mask).and_then(|v| String::from_utf8(v.value).ok()) {
                    Some(text) => valid_mask(&text),
                    None => continue,
                }
            } else if mask.kind() == LIST_EXPR {
                mask.children().count() == 7
            } else {
                continue;
            };
            if !valid {
                cx.report(mask, "this week mask is not seven flags or a list of day names").emit();
            }
        }
    }
}

/// Whether a week mask string is seven `0`/`1` flags or a run of day abbreviations.
fn valid_mask(text: &str) -> bool {
    let compact: String = text.chars().filter(|c| !c.is_whitespace()).collect();
    if compact.is_empty() {
        return true;
    }
    if compact.chars().all(|c| c == '0' || c == '1') {
        return compact.len() == 7;
    }
    let mut rest = compact.as_str();
    while !rest.is_empty() {
        let Some(day) =
            ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"].iter().find(|d| rest.starts_with(**d))
        else {
            return false;
        };
        rest = &rest[day.len()..];
    }
    true
}
