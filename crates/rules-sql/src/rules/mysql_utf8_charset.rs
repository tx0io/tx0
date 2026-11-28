use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_sql::Dialect;
use tx0_syntax::TokenId;

use super::info;
use crate::syntax::dialect;

/// MySQL's `utf8` (`utf8mb3`) stores at most three bytes per character, so emoji and other
/// characters outside the Basic Multilingual Plane are rejected or cut off. `utf8mb4` is
/// the full UTF-8.
pub(crate) struct MysqlUtf8Charset(RuleInfo);

impl MysqlUtf8Charset {
    pub(crate) fn new() -> Self {
        Self(info(
            "mysql-utf8-charset",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "a MySQL character set or collation is `utf8`, which holds only three bytes per character",
        ))
    }
}

impl Default for MysqlUtf8Charset {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for MysqlUtf8Charset {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let tree = cx.tree();
        if dialect(tree.root()) != Dialect::MySql {
            return;
        }
        let count = u32::try_from(tree.tokens().len()).unwrap_or(u32::MAX);
        for id in 1..count {
            let token = tree.token(TokenId(id));
            let text = token.text().to_ascii_lowercase();
            let charset = text == b"utf8"
                || text == b"utf8mb3"
                || text.starts_with(b"utf8_")
                || text.starts_with(b"utf8mb3_");
            if !charset {
                continue;
            }
            let previous = tree.token(TokenId(id - 1));
            let set_by = [b"charset".as_slice(), b"set", b"collate", b"="]
                .iter()
                .any(|w| previous.text().eq_ignore_ascii_case(w));
            if set_by {
                super::report_token(
                    cx,
                    token,
                    "`utf8` in MySQL holds only three bytes per character; use `utf8mb4`",
                )
                .emit();
            }
        }
    }
}
