use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_sql::kind::{JOIN_CONDITION, JOIN_EXPR, NAME_REF, SUBQUERY, USING_CLAUSE};

use super::info;
use crate::scope::{table_of, tables};
use crate::syntax::parts;

/// `a JOIN b ON a.x = c.y`: the condition of a join does not mention the table it joins,
/// so every row of `b` pairs with every matching row of the others, a cross join in
/// disguise. Usually an alias was mistyped.
pub(crate) struct JoinConditionOneSided(RuleInfo);

impl JoinConditionOneSided {
    pub(crate) fn new() -> Self {
        Self(info(
            "join-condition-one-sided",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "the condition of a join does not refer to the table being joined",
        ))
    }
}

impl Default for JoinConditionOneSided {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for JoinConditionOneSided {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for join in cx.nodes_of(JOIN_EXPR) {
            let Some(condition) = join.child(JOIN_CONDITION) else { continue };
            let right =
                join.children().filter(|c| c.kind() != JOIN_CONDITION && c.kind() != USING_CLAUSE).last();
            let Some(right) = right else { continue };
            let joined: Vec<String> = if right.kind() == JOIN_EXPR {
                tables(right).iter().filter_map(|t| t.reference().map(str::to_owned)).collect()
            } else {
                table_of(right).and_then(|t| t.reference().map(str::to_owned)).into_iter().collect()
            };
            if joined.is_empty() {
                continue;
            }
            let mut qualifiers = Vec::new();
            let mut all_qualified = true;
            for name in condition.descendants().filter(|n| n.kind() == NAME_REF) {
                if name.ancestors().take_while(|a| *a != condition).any(|a| a.kind() == SUBQUERY)
                    || name.parent().is_some_and(|p| {
                        p.kind() == tx0_sql::kind::CALL_EXPR && p.first_child() == Some(name)
                    })
                {
                    continue;
                }
                let p = parts(name);
                if p.len() < 2 {
                    all_qualified = false;
                    break;
                }
                qualifiers.push(p[p.len() - 2].clone());
            }
            if all_qualified && !qualifiers.is_empty() && !qualifiers.iter().any(|q| joined.contains(q)) {
                super::report(
                    cx,
                    condition,
                    format!("this condition does not mention `{}`, the table it joins", joined[0]),
                )
                .emit();
            }
        }
    }
}
