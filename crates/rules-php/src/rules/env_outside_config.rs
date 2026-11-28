use tx0_rule::Context;

use crate::syntax::calls;

rule! {
    /// `env('MAIL_HOST')` in a controller, model or service of a Laravel application: once
    /// the configuration is cached with `php artisan config:cache`, `.env` is no longer
    /// loaded and `env()` returns `null` everywhere outside the configuration files. Read
    /// the value in `config/*.php` and use `config('mail.host')`. Files under `config/`,
    /// `bootstrap/`, `database/` and `tests/`, and files without a Laravel namespace, are
    /// left alone.
    EnvOutsideConfig,
    "env-outside-config",
    Recommended,
    Warning,
    ["bug"],
    "`env()` is read outside the configuration files of a Laravel application",
}

fn check(cx: &mut Context<'_>) {
    if !cx.text().contains("env(") {
        return;
    }
    let path = cx.path();
    let laravel = cx.text().contains("namespace App\\") || cx.text().contains("use Illuminate\\");
    let excluded = ["config/", "bootstrap/", "database/", "tests/", "/Foundation/", "/Support/"]
        .iter()
        .any(|d| path.contains(d))
        || path.starts_with("config")
        || path.ends_with("helpers.php");
    if !laravel || excluded {
        return;
    }
    let found: Vec<_> = calls(cx).filter(|c| c.name() == "env").map(|c| c.node).collect();
    for node in found {
        cx.report(node, "`env()` returns `null` here once the configuration is cached")
            .note("read the value in a configuration file and use `config()`")
            .emit();
    }
}
