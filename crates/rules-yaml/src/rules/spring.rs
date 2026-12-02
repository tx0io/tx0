//! Spring Boot configuration in `application.yml` and `bootstrap.yml` and their profile
//! files: settings that expose the inside of a running application.
//!
//! Spring reads a key written nested, `server: {error: {include-stacktrace: ...}}`, or
//! dotted, `server.error.include-stacktrace`, or mixed, and in relaxed form: `-`, `_` and
//! case do not matter. Files and documents for a development, local, test or demo profile
//! are left alone: these settings are made for them. A document that names its profile in
//! `spring.config.activate.on-profile` or the older `spring.profiles` counts as for that
//! profile. Files under directories of samples, examples and demos are left alone too.

use tx0_config::{Level, Tier};
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use super::{documents, rule};
use crate::syntax::{Kind, Node};

pub(super) fn all() -> Vec<Box<dyn Rule>> {
    vec![
        Box::new(ActuatorExposesAll::new()),
        Box::new(H2ConsoleEnabled::new()),
        Box::new(StackTraceInErrors::new()),
    ]
}

/// Profile names that mark settings for development rather than production.
const NOT_PRODUCTION: [&str; 9] = ["dev", "local", "test", "demo", "debug", "h2", "example", "sample", "it"];

/// Whether a profile name is one for development.
fn development(profile: &str) -> bool {
    profile
        .to_ascii_lowercase()
        .split(|c: char| !c.is_ascii_alphanumeric())
        .any(|word| NOT_PRODUCTION.iter().any(|p| word == *p || (p.len() > 2 && word.starts_with(p))))
}

/// Whether a directory holds samples or demos, as `samples`, `spring-boot-admin-samples` or
/// `mall-demo`, whose settings show a feature rather than run in production.
fn showcase(dir: &str) -> bool {
    dir.to_ascii_lowercase()
        .split(['-', '_', '.'])
        .any(|w| matches!(w, "sample" | "samples" | "example" | "examples" | "demo" | "demos"))
}

/// The documents of a Spring configuration file for production, if the file is one.
fn production_documents<'a>(cx: &Context<'a>) -> Vec<Node<'a>> {
    let path = cx.path();
    let name = path.rsplit('/').next().unwrap_or(path).to_ascii_lowercase();
    let Some(stem) = name.strip_suffix(".yml").or_else(|| name.strip_suffix(".yaml")) else {
        return Vec::new();
    };
    let Some(rest) = stem.strip_prefix("application").or_else(|| stem.strip_prefix("bootstrap")) else {
        return Vec::new();
    };
    if !rest.is_empty() && !rest.starts_with('-') {
        return Vec::new();
    }
    if development(rest) || path.split('/').any(showcase) {
        return Vec::new();
    }
    documents(cx, Kind::Other)
        .into_iter()
        .filter(|doc| {
            let profiles = lookup(*doc, &["spring", "config", "activate", "onprofile"])
                .or_else(|| lookup(*doc, &["spring", "profiles"]).filter(|n| !n.is_mapping()));
            !profiles.is_some_and(|p| p.strings().iter().any(|s| development(s)))
        })
        .collect()
}

/// A key in relaxed form: lower case, without `-` and `_`.
fn relaxed(key: &str) -> String {
    key.chars().filter(|c| *c != '-' && *c != '_').map(|c| c.to_ascii_lowercase()).collect()
}

/// The value at a path of relaxed keys, written nested, dotted or mixed.
fn lookup<'a>(node: Node<'a>, path: &[&str]) -> Option<Node<'a>> {
    lookup_entry(node, path).map(|(_, v)| v)
}

/// The key node and the value at a path of relaxed keys.
fn lookup_entry<'a>(node: Node<'a>, path: &[&str]) -> Option<(SyntaxNode<'a>, Node<'a>)> {
    if path.is_empty() || !node.is_mapping() {
        return None;
    }
    for entry in node.entries() {
        let parts: Vec<String> = entry.key.split('.').map(relaxed).collect();
        if parts.len() > path.len() || parts.iter().zip(path).any(|(a, b)| a != b) {
            continue;
        }
        let Some(value) = entry.value else { continue };
        if parts.len() == path.len() {
            return Some((entry.key_node(), value));
        }
        if let Some(found) = lookup_entry(value, &path[parts.len()..]) {
            return Some(found);
        }
    }
    None
}

rule!(
    ActuatorExposesAll,
    "spring:actuator-exposes-all",
    Tier::Recommended,
    Level::Warning,
    &["security", "cwe-200"],
    "Every Spring Boot actuator endpoint is exposed over the web, heap dumps and configuration included",
    |cx| {
        let mut found = Vec::new();
        for doc in production_documents(cx) {
            let Some((key, value)) =
                lookup_entry(doc, &["management", "endpoints", "web", "exposure", "include"])
            else {
                continue;
            };
            if !value.strings().iter().any(|s| s.split(',').any(|p| p.trim() == "*")) {
                continue;
            }
            // An exclusion of the endpoints that reveal memory and configuration makes it a choice.
            let excluded = lookup(doc, &["management", "endpoints", "web", "exposure", "exclude"])
                .map(|n| n.strings().join(","))
                .unwrap_or_default();
            if ["heapdump", "env"].iter().all(|e| excluded.split(',').any(|p| p.trim() == *e)) {
                continue;
            }
            found.push(key);
        }
        for key in found {
            cx.report(key, "every actuator endpoint is exposed over the web, `heapdump` and `env` included")
                .note("a heap dump holds the keys and tokens in memory; list the endpoints that are meant to be public")
                .emit();
        }
    }
);

rule!(
    H2ConsoleEnabled,
    "spring:h2-console-enabled",
    Tier::Strict,
    Level::Warning,
    &["security", "cwe-489"],
    "The H2 database console is switched on in a configuration that is not for development",
    |cx| {
        let mut found = Vec::new();
        for doc in production_documents(cx) {
            if let Some((key, value)) = lookup_entry(doc, &["spring", "h2", "console", "enabled"])
                && value.is_true()
            {
                found.push(key);
            }
        }
        for key in found {
            cx.report(key, "the H2 web console is switched on")
                .note("the console runs any SQL and can load classes on the server; keep it to a development profile")
                .emit();
        }
    }
);

rule!(
    StackTraceInErrors,
    "spring:stack-trace-in-errors",
    Tier::Strict,
    Level::Warning,
    &["security", "cwe-209"],
    "Error responses always include the stack trace of the exception",
    |cx| {
        let mut found = Vec::new();
        for doc in production_documents(cx) {
            if let Some((key, value)) = lookup_entry(doc, &["server", "error", "includestacktrace"])
                && value.scalar().is_some_and(|s| s.eq_ignore_ascii_case("always"))
            {
                found.push(key);
            }
        }
        for key in found {
            cx.report(key, "every error response carries the stack trace")
                .note("stack traces show classes, libraries and versions to anyone who causes an error; use `never` or `on_param`")
                .emit();
        }
    }
);
