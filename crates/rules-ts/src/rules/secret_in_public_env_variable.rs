use std::collections::HashSet;

use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};
use tx0_ts::kind::MEMBER_EXPR;

use super::info;

/// `process.env.NEXT_PUBLIC_STRIPE_SECRET_KEY`, `import.meta.env.VITE_DB_PASSWORD`: build
/// tools copy environment variables with these prefixes into the JavaScript they send to
/// browsers, so that anyone who opens the page can read them. A secret, password or
/// private key named so is published with the site (CWE-200).
///
/// Reported are reads of `process.env` variables whose names start with `NEXT_PUBLIC_`,
/// `REACT_APP_`, `EXPO_PUBLIC_`, `GATSBY_` or `VUE_APP_`, and of `import.meta.env`
/// variables whose names start with `VITE_` or `PUBLIC_`, when the rest of the name has
/// the word `SECRET`, `PASSWORD` or `PASSWD`, `PRIVATE` followed by `KEY`, or `SERVICE`
/// followed by `ROLE`. Keys made to be public, as publishable, anonymous or site keys, do
/// not have these words. Each name is reported once per file.
pub(crate) struct SecretInPublicEnvVariable(RuleInfo);

impl SecretInPublicEnvVariable {
    pub(crate) fn new() -> Self {
        Self(info(
            "secret-in-public-env-variable",
            Tier::Strict,
            Level::Warning,
            &["security", "cwe-200"],
            "a secret is read from an environment variable that the build copies into the code sent to browsers",
        ))
    }
}

impl Default for SecretInPublicEnvVariable {
    fn default() -> Self {
        Self::new()
    }
}

const PROCESS_PREFIXES: &[&str] = &["NEXT_PUBLIC_", "REACT_APP_", "EXPO_PUBLIC_", "GATSBY_", "VUE_APP_"];
const META_PREFIXES: &[&str] = &["VITE_", "PUBLIC_"];

/// Whether the words of a variable name, without its prefix, say it holds a secret.
fn secret_name(rest: &str) -> bool {
    let words: Vec<&str> = rest.split('_').collect();
    words.iter().enumerate().any(|(i, w)| {
        let next = words.get(i + 1).copied();
        matches!(*w, "SECRET" | "SECRETS" | "PASSWORD" | "PASSWD")
            || (*w == "PRIVATE" && next == Some("KEY"))
            || (*w == "SERVICE" && next == Some("ROLE"))
    })
}

impl Rule for SecretInPublicEnvVariable {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[MEMBER_EXPR]).text(&[
            "NEXT_PUBLIC_",
            "REACT_APP_",
            "EXPO_PUBLIC_",
            "GATSBY_",
            "VUE_APP_",
            "VITE_",
            "PUBLIC_",
        ])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut seen = HashSet::new();
        let mut found = Vec::new();
        for member in cx.nodes_of(MEMBER_EXPR) {
            let Some(name) = member.last_token().and_then(|t| std::str::from_utf8(t.text()).ok()) else {
                continue;
            };
            let Some(object) = member.first_child() else { continue };
            let object: Vec<u8> =
                object.text().iter().copied().filter(|b| !b.is_ascii_whitespace()).collect();
            let prefixes = match object.as_slice() {
                b"process.env" => PROCESS_PREFIXES,
                b"import.meta.env" => META_PREFIXES,
                _ => continue,
            };
            let Some(rest) = prefixes.iter().find_map(|p| name.strip_prefix(p)) else { continue };
            if secret_name(rest) && seen.insert(name.to_owned()) {
                found.push((member, name.to_owned()));
            }
        }
        for (member, name) in found {
            cx.report(member, format!("`{name}` is built into the code sent to browsers, so this secret is public"))
                .note("read the secret on the server under a name without the public prefix, and rotate the exposed value")
                .emit();
        }
    }
}
