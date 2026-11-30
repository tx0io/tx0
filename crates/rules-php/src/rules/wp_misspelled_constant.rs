use tx0_rule::Context;

use super::wordpress_config::{CONSTANTS, defines};

rule! {
    /// `define('WP_DEBUG_LOGS', true)` or `define('wp_debug', true)` in `wp-config.php`
    /// defines a constant that `WordPress` never reads, since constant names are case
    /// sensitive and the intended one is `WP_DEBUG_LOG`. The setting silently has no effect.
    ///
    /// Reported, in a file that defines at least one other `WordPress` setting, is the
    /// `define` of a name that `WordPress` does not read but that differs from one of its
    /// settings only in case, or in one character for names of eight characters or more.
    WpMisspelledConstant,
    "wp-misspelled-constant",
    Recommended,
    Warning,
    ["bug"],
    "a constant in a WordPress configuration is a misspelling of a setting WordPress reads, so it has no effect",
}

/// Whether two names differ in exactly one inserted, removed or replaced character.
fn one_edit(a: &str, b: &str) -> bool {
    let (a, b) = (a.as_bytes(), b.as_bytes());
    let (short, long) = if a.len() <= b.len() { (a, b) } else { (b, a) };
    if long.len() - short.len() > 1 {
        return false;
    }
    let prefix = short.iter().zip(long).take_while(|(x, y)| x == y).count();
    if short.len() == long.len() {
        prefix < short.len() && short[prefix + 1..] == long[prefix + 1..]
    } else {
        short[prefix..] == long[prefix + 1..]
    }
}

/// The setting that `name` misspells, if any.
fn intended(name: &str) -> Option<&'static str> {
    if CONSTANTS.contains(&name) {
        return None;
    }
    CONSTANTS.iter().copied().find(|known| known.eq_ignore_ascii_case(name)).or_else(|| {
        (name.len() >= 8)
            .then(|| CONSTANTS.iter().copied().find(|known| known.len() >= 8 && one_edit(known, name)))
            .flatten()
    })
}

fn check(cx: &mut Context<'_>) {
    let defines = defines(cx);
    if !defines.iter().any(|d| CONSTANTS.contains(&d.name.as_str())) {
        return;
    }
    let found: Vec<_> =
        defines.into_iter().filter_map(|d| Some((d.call.node, intended(&d.name)?, d.name))).collect();
    for (node, known, name) in found {
        cx.report(node, format!("WordPress does not read `{name}`; the setting is `{known}`")).emit();
    }
}

#[cfg(test)]
mod tests {
    use super::{intended, one_edit};

    #[test]
    fn misspellings() {
        assert!(one_edit("WP_DEBUG_LOG", "WP_DEBUG_LOGS"));
        assert!(one_edit("WP_DEBUG_LOG", "WP_DEBUG_LOC"));
        assert!(one_edit("WP_CACHE", "WP_CACH"));
        assert!(!one_edit("WP_CACHE", "WP_CACHE"));
        assert!(!one_edit("WP_DEBUG", "WP_DEBUG_LOG"));
        assert_eq!(intended("wp_debug"), Some("WP_DEBUG"));
        assert_eq!(intended("WP_POST_REVISION"), Some("WP_POST_REVISIONS"));
        assert_eq!(intended("WP_DEBUG"), None);
        assert_eq!(intended("MY_PLUGIN_VERSION"), None);
    }
}
