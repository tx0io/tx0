use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_sql::kind::{ALTER_KW, BY_KW, CREATE_KW, EQ, GENERIC_STMT, IDENT, QUOTED_IDENT, STRING};

use super::info;

/// `CREATE USER app IDENTIFIED BY 'secret'`, `CREATE LOGIN x WITH PASSWORD = '...'`,
/// `ALTER ROLE r PASSWORD '...'`: a password written into a script ends up in version
/// control and in every copy of it. A variable of the deployment tool, or a secret
/// store, keeps it out.
///
/// Hashed passwords (`IDENTIFIED BY VALUES`, `PASSWORD = 0x... HASHED`) and variables are
/// left alone.
pub(crate) struct HardcodedPassword(RuleInfo);

impl HardcodedPassword {
    pub(crate) fn new() -> Self {
        Self(info(
            "hardcoded-password",
            Tier::Recommended,
            Level::Error,
            &["security", "cwe-798"],
            "a user, login or role is created or changed with a password written in the script",
        ))
    }
}

impl Default for HardcodedPassword {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for HardcodedPassword {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for statement in cx.nodes_of(GENERIC_STMT) {
            let tokens: Vec<_> = statement.child_tokens().collect();
            let Some(first) = tokens.first() else { continue };
            if first.kind() != CREATE_KW && first.kind() != ALTER_KW {
                continue;
            }
            let about_account = tokens.iter().take(6).any(|t| {
                [b"user".as_slice(), b"login", b"role"].iter().any(|w| t.text().eq_ignore_ascii_case(w))
            });
            if !about_account || tokens.iter().any(|t| t.text().eq_ignore_ascii_case(b"hashed")) {
                continue;
            }
            for (i, token) in tokens.iter().enumerate() {
                let literal = if token.text().eq_ignore_ascii_case(b"password") {
                    let mut next = i + 1;
                    if tokens.get(next).is_some_and(|t| t.kind() == EQ) {
                        next += 1;
                    }
                    tokens.get(next).filter(|t| t.kind() == STRING)
                } else if token.text().eq_ignore_ascii_case(b"identified")
                    && tokens.get(i + 1).is_some_and(|t| t.kind() == BY_KW)
                {
                    tokens.get(i + 2).filter(|t| {
                        (t.kind() == STRING || t.kind() == IDENT || t.kind() == QUOTED_IDENT)
                            && !t.text().eq_ignore_ascii_case(b"values")
                    })
                } else {
                    None
                };
                // Substitution variables of the client, `"&pass"`, are not passwords.
                let literal = literal.filter(|t| {
                    !t.text().contains(&b'&') && !t.text().contains(&b'$') && !t.text().starts_with(b":")
                });
                if let Some(literal) = literal {
                    super::report_token(cx, *literal, "a password is written into the script").emit();
                    break;
                }
            }
        }
    }
}
