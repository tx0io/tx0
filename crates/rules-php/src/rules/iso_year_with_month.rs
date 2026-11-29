use tx0_rule::Context;

use super::date_format::{formats, letters};

rule! {
    /// `date('o-m-d')`: `o` is the year of the ISO week, which differs from the calendar
    /// year in the last days of December and the first of January, so the date jumps a
    /// year there. With a month or day of the month, the calendar year `Y` was meant; `o`
    /// belongs with the week number `W`.
    IsoYearWithMonth,
    "iso-year-with-month",
    Recommended,
    Error,
    ["bug"],
    "a date format combines the ISO week year with a month or day",
}

fn check(cx: &mut Context<'_>) {
    if !cx.text().contains('o') {
        return;
    }
    let found: Vec<_> = formats(cx)
        .into_iter()
        .filter(|(_, f)| {
            let l = letters(f);
            l.contains(&'o')
                && !l.contains(&'W')
                && l.iter().any(|c| matches!(c, 'm' | 'n' | 'd' | 'j' | 'F' | 'M'))
        })
        .collect();
    for (node, format) in found {
        cx.report(node, format!("`o` in `{format}` is the ISO week year, not the calendar year"))
            .note("use `Y` with months and days; `o` belongs with `W`")
            .emit();
    }
}
