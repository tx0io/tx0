use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_sql::Dialect;
use tx0_sql::kind::{NAMED_ARG, VARIABLE};
use tx0_syntax::TokenId;

use super::info;
use crate::scope::Scopes;
use crate::syntax::dialect;

/// In T-SQL, a variable must be declared in the batch or routine that uses it; one that is
/// not makes the batch fail with "must declare the scalar variable". A `GO` between the
/// declaration and the use is a common cause: it ends the batch, and the variable with it.
pub(crate) struct UndeclaredVariable(RuleInfo);

impl UndeclaredVariable {
    pub(crate) fn new() -> Self {
        Self(info(
            "undeclared-variable",
            Tier::Recommended,
            Level::Error,
            &["bug"],
            "a T-SQL variable is used in a batch or routine that does not declare it",
        ))
    }
}

impl Default for UndeclaredVariable {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for UndeclaredVariable {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let tree = cx.tree();
        if dialect(tree.root()) != Dialect::TSql || !tree.errors().is_empty() {
            return;
        }
        let scopes = Scopes::of(cx);
        let count = u32::try_from(tree.tokens().len()).unwrap_or(u32::MAX);
        let mut reported: std::collections::HashSet<String> = std::collections::HashSet::new();
        for id in 0..count {
            let token = tree.token(TokenId(id));
            if token.kind() != VARIABLE || token.text().starts_with(b"@@") || token.text().len() < 2 {
                continue;
            }
            // `@name = value` passes an argument to a parameter of the callee.
            let parent = token.parent();
            if parent.kind() == NAMED_ARG && parent.first_token().is_some_and(|t| t.id() == token.id()) {
                continue;
            }
            // `proc @name = value` without `EXEC`, at the start of a batch, and MySQL's
            // `DEFINER = 'user'@'host'`.
            let argument = parent.kind() == tx0_sql::kind::GENERIC_STMT
                && token.next_token().is_some_and(|n| n.kind() == tx0_sql::kind::EQ);
            // A statement never starts with a variable; a client's `@script` line does.
            let starts = parent.kind() == tx0_sql::kind::GENERIC_STMT
                && parent.first_token().is_some_and(|t| t.id() == token.id());
            if starts || argument || matches!(token.text().get(1), Some(b'\'' | b'"' | b'`')) {
                continue;
            }
            if scopes.resolve(token).is_some() {
                continue;
            }
            let name = String::from_utf8_lossy(token.text()).into_owned();
            let key = format!("{}:{}", crate::symbol(parent), name.to_lowercase());
            if reported.contains(&key) {
                continue;
            }
            reported.insert(key);
            super::report(cx, parent, format!("`{name}` is not declared in this batch or routine")).emit();
        }
    }
}
