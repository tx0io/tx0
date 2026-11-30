use tx0_php::kind::FALSE_KW;
use tx0_rule::Context;

use super::wordpress_config::defines;
use crate::syntax::literal_keyword;

rule! {
    /// `define('DISALLOW_FILE_EDIT', false)` keeps the theme and plugin editors of the
    /// dashboard, with which an administrator account, or whoever took it over, writes PHP
    /// that the server runs. `DISALLOW_FILE_MODS` does the same for installing code,
    /// `DISALLOW_UNFILTERED_HTML` for scripts in posts, and `FORCE_SSL_ADMIN` for logins
    /// over plain HTTP. Setting such a constant to `false` turns the protection off on
    /// purpose; leaving it out keeps the `WordPress` default.
    ///
    /// Reported is a `define` of one of these constants to `false`, as a statement at the
    /// top of a file outside tests. A `define` inside a condition usually sets a default.
    WpHardeningDisabled,
    "wp-hardening-disabled",
    Strict,
    Warning,
    ["security", "cwe-94"],
    "a WordPress protection, such as the ban on editing code in the dashboard, is turned off",
}

fn check(cx: &mut Context<'_>) {
    if cx.path().contains("test") {
        return;
    }
    let found: Vec<_> = defines(cx)
        .into_iter()
        .filter(super::wordpress_config::Define::top_level)
        .filter_map(|d| {
            let what = match d.name.as_str() {
                "DISALLOW_FILE_EDIT" => "the theme and plugin editors stay on",
                "DISALLOW_FILE_MODS" => "plugins and themes can be installed and changed from the dashboard",
                "DISALLOW_UNFILTERED_HTML" => "editors may put scripts into posts",
                "FORCE_SSL_ADMIN" => "logins and the dashboard may go over plain HTTP",
                _ => return None,
            };
            (d.value().and_then(literal_keyword) == Some(FALSE_KW))
                .then(|| (d.call.node, d.name.clone(), what))
        })
        .collect();
    for (node, name, what) in found {
        cx.report(node, format!("`{name}` is false, so {what}")).emit();
    }
}
