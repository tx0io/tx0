use tx0_rule::Context;

use super::wordpress_config::{SECRETS, defines};
use crate::syntax::string_value;

/// The text of the sample configuration that a site has to replace.
const PLACEHOLDER: &str = "put your unique phrase here";

/// The shortest key that is not reported. The keys `WordPress` generates are 64 characters.
const SHORTEST: usize = 32;

rule! {
    /// `define('AUTH_KEY', 'put your unique phrase here')`: the keys and salts of
    /// `wp-config.php` sign the login cookies and nonces of a site. Left at the text of the
    /// sample, empty, or short, they can be guessed, and with them anyone can forge a login
    /// cookie. Generate long random values for each site, for example with the secret key
    /// service of `WordPress.org`, or read them from the environment.
    ///
    /// Reported is a `define` of one of the eight keys and salts to the sample text, or to
    /// a literal shorter than 32 characters. Files named like the sample configuration are
    /// left alone.
    WpWeakSecretKey,
    "wp-weak-secret-key",
    Recommended,
    Warning,
    ["security", "cwe-1392"],
    "a WordPress key or salt is the sample text, empty or short, so login cookies can be forged",
}

fn check(cx: &mut Context<'_>) {
    if cx.path().contains("sample") {
        return;
    }
    let found: Vec<_> = defines(cx)
        .into_iter()
        .filter(|d| SECRETS.contains(&d.name.as_str()))
        .filter_map(|d| {
            let value = string_value(d.value()?)?;
            let why = if value == PLACEHOLDER {
                "still has the text of the sample configuration"
            } else if value.trim().is_empty() {
                "is empty"
            } else if value.chars().count() < SHORTEST {
                "is too short to resist guessing"
            } else {
                return None;
            };
            Some((d.call.node, d.name, why))
        })
        .collect();
    for (node, name, why) in found {
        cx.report(node, format!("`{name}` {why}"))
            .note("anyone who knows the keys can forge login cookies; use 64 random characters")
            .emit();
    }
}
