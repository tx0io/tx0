use tx0_rule::Context;

use super::date_format::{formats, letters};

rule! {
    /// `date('Y-m-d h:i:s')`: `h` and `g` give the hour on a 12-hour clock, so 3 in the
    /// morning and 3 in the afternoon print the same, and nothing in the format tells
    /// them apart. `H` gives the 24-hour clock; with `h`, `a` or `A` adds am or pm.
    TwelveHourWithoutMeridiem,
    "twelve-hour-without-meridiem",
    Recommended,
    Error,
    ["bug"],
    "a date format has a 12-hour clock hour but no am or pm",
}

fn check(cx: &mut Context<'_>) {
    let found: Vec<_> = formats(cx)
        .into_iter()
        .filter(|(_, f)| {
            let l = letters(f);
            l.iter().any(|c| matches!(c, 'h' | 'g'))
                && !l.iter().any(|c| matches!(c, 'a' | 'A'))
                && l.iter().any(|c| matches!(c, 'i' | 's' | 'd' | 'Y' | 'm'))
        })
        .collect();
    for (node, format) in found {
        cx.report(node, format!("`{format}` shows a 12-hour clock without am or pm"))
            .note("use `H` for the 24-hour clock, or add `A`")
            .emit();
    }
}
