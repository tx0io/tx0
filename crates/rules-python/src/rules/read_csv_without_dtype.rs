use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use crate::api::{Args, calls_named};

use super::info;

/// Without `dtype`, pandas infers each column's type from the data: identifiers with leading
/// zeros become integers, a column with one odd value becomes `object`, and the result
/// changes with the file. Giving the types makes the read predictable and faster.
pub(crate) struct ReadCsvWithoutDtype(RuleInfo);

impl ReadCsvWithoutDtype {
    pub(crate) fn new() -> Self {
        Self(info(
            "read-csv-without-dtype",
            Tier::Strict,
            Level::Note,
            &["maintainability"],
            "a table is read with `pandas.read_csv` or `read_table` without `dtype`, so column types are guessed",
        ))
    }
}

impl Default for ReadCsvWithoutDtype {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ReadCsvWithoutDtype {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("read_") {
            return;
        }
        let mut scopes = None;
        for (call, name) in calls_named(cx, &mut scopes, &["pandas.read_csv", "pandas.read_table"]) {
            let Some(args) = Args::of(call) else { continue };
            if args.keyword("dtype").is_none() && !args.unpacked {
                let short = name.trim_start_matches("pandas.");
                cx.report(call, format!("`{short}` guesses the type of every column without `dtype`")).emit();
            }
        }
    }
}
