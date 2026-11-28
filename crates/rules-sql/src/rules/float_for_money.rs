use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_sql::kind::{COLUMN_DEF, DATA_TYPE};

use super::info;
use crate::syntax::normalize;

/// A column for an amount of money as `float` or `real`: binary floating point cannot hold
/// most decimal fractions exactly, so sums are off by small amounts. `numeric` or
/// `decimal` keep cents exact.
pub(crate) struct FloatForMoney(RuleInfo);

impl FloatForMoney {
    pub(crate) fn new() -> Self {
        Self(info(
            "float-for-money",
            Tier::Strict,
            Level::Warning,
            &["bug"],
            "a column named as an amount of money has a floating-point type",
        ))
    }
}

impl Default for FloatForMoney {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for FloatForMoney {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for column in cx.nodes_of(COLUMN_DEF) {
            let Some(name) = column.first_token().map(|t| normalize(t.text())) else { continue };
            let money = ["price", "amount", "cost", "balance", "salary", "total_price", "fee", "payment"]
                .iter()
                .any(|w| name == *w || name.ends_with(&format!("_{w}")));
            if !money {
                continue;
            }
            let Some(data_type) = column
                .child(DATA_TYPE)
                .and_then(tx0_syntax::SyntaxNode::first_token)
                .map(|t| normalize(t.text()))
            else {
                continue;
            };
            if matches!(
                data_type.as_str(),
                "float" | "real" | "double" | "float4" | "float8" | "binary_float" | "binary_double"
            ) {
                super::report(
                    cx,
                    column,
                    format!(
                        "`{name}` holds money as `{data_type}`, which rounds decimal fractions; use `numeric`"
                    ),
                )
                .emit();
            }
        }
    }
}
