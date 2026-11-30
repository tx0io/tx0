//! Request values that reach a file path, a redirect or an outgoing connection within one
//! function. See [`super::request`] for what counts as a request value.

use tx0_config::{Level, RuleInfo, Tier};
use tx0_kotlin::kind::*;
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use super::info;
use super::request::{may_have_requests, request_value};
use crate::scope::Scopes;
use crate::syntax::*;

/// `File(uploads, call.parameters["name"]!!)` opens whatever path the client names: a name
/// such as `../../etc/passwd` walks out of the directory, and the server reads, writes or
/// sends a file the client should never reach (CWE-22). The path has to be checked, for
/// example by resolving it with `normalize()` and testing that it still starts with the
/// directory, or replaced by an identifier looked up on the server.
///
/// Reported for a value read from the request in the same function (Ktor's
/// `call.parameters` and `call.request`, a parameter bound with `@RequestParam` or
/// `@PathVariable`, a servlet request's `getParameter`), directly or through local
/// variables, given to `File`, `FileInputStream`, `FileOutputStream`, `FileReader`,
/// `FileWriter`, `Paths.get`, `Path.of` or `resolve`, when the function does not test it
/// in a condition first.
pub(crate) struct RequestPathInFileAccess(RuleInfo);

/// `call.respondRedirect(call.parameters["next"]!!)` sends the user wherever the link says.
/// A link to the trusted site that redirects to a look-alike login page is the classic
/// phishing step (CWE-601). Redirect only to paths of the site, or to addresses from a
/// list the server keeps.
///
/// Reported for a request value, as for `request-path-in-file-access`, given to Ktor's
/// `respondRedirect`, a servlet response's `sendRedirect`, `RedirectView`, or returned in
/// a `"redirect:"` view name of a Spring controller.
pub(crate) struct OpenRedirect(RuleInfo);

/// `URL(call.parameters["url"]).readText()` makes the server fetch any address the client
/// names, including services inside the network and cloud metadata endpoints that are not
/// reachable from outside (CWE-918). Fetch only addresses the server chose, or check the
/// host against a list.
///
/// Reported for a request value, as for `request-path-in-file-access`, given to `URL(...)`
/// that is then opened or read, to the request functions of an HTTP client (`get`, `post`,
/// `request` and the like on a receiver named as a client), to `getForObject`,
/// `getForEntity`, `postForObject`, `exchange`, or to `url(...)` of a request builder.
pub(crate) struct RequestUrlFetched(RuleInfo);

impl RequestPathInFileAccess {
    pub(crate) fn new() -> Self {
        Self(info(
            "request-path-in-file-access",
            Tier::Recommended,
            Level::Warning,
            &["security", "cwe-22"],
            "a file is opened or resolved at a path taken from an HTTP request without a check",
        ))
    }
}

impl OpenRedirect {
    pub(crate) fn new() -> Self {
        Self(info(
            "open-redirect",
            Tier::Strict,
            Level::Warning,
            &["security", "cwe-601"],
            "a handler redirects to a location taken from the request without a check",
        ))
    }
}

impl RequestUrlFetched {
    pub(crate) fn new() -> Self {
        Self(info(
            "request-url-fetched",
            Tier::Strict,
            Level::Warning,
            &["security", "cwe-918"],
            "a server connects to an address taken from an incoming request without a check",
        ))
    }
}

impl Default for RequestPathInFileAccess {
    fn default() -> Self {
        Self::new()
    }
}

impl Default for OpenRedirect {
    fn default() -> Self {
        Self::new()
    }
}

impl Default for RequestUrlFetched {
    fn default() -> Self {
        Self::new()
    }
}

/// Reports `arg` when it carries a request value.
fn report_input(cx: &mut Context<'_>, scopes: &Scopes<'_>, arg: SyntaxNode<'_>, what: &str, note: &str) {
    let Some(source) = request_value(scopes, arg) else { return };
    let message = format!("{what} comes from the request (`{}`) without a check", cx.one_line(source));
    cx.report(arg, message).note(note).emit();
}

impl Rule for RequestPathInFileAccess {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !may_have_requests(cx) {
            return;
        }
        let scopes = Scopes::of(cx);
        let wanted = [
            "File",
            "FileInputStream",
            "FileOutputStream",
            "FileReader",
            "FileWriter",
            "get",
            "of",
            "resolve",
        ];
        for call in calls_named(cx, &wanted) {
            let name = call.name().unwrap_or("");
            let args = match name {
                "get" if call.receiver().is_some_and(|r| names(r, "Paths")) => call.args(),
                "of" if call.receiver().is_some_and(|r| names(r, "Path")) => call.args(),
                "resolve" if call.receiver().is_some() && call.arg_count() == 1 => call.args(),
                "get" | "of" | "resolve" => continue,
                _ if call.callee.kind() == NAME_REF && !names_only(call.node) => call.args(),
                _ => continue,
            };
            for arg in args {
                report_input(
                    cx,
                    &scopes,
                    arg,
                    "the file path",
                    "check that the resolved path stays in its directory",
                );
            }
        }
    }
}

impl Rule for OpenRedirect {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !may_have_requests(cx) {
            return;
        }
        let scopes = Scopes::of(cx);
        let note = "redirect only to paths of the site, or to addresses from a list";
        for call in calls_named(cx, &["respondRedirect", "sendRedirect", "RedirectView"]) {
            if let Some(&target) = call.args().first() {
                report_input(cx, &scopes, target, "the redirect target", note);
            }
        }
        if !cx.text_has("redirect:") {
            return;
        }
        for node in cx.nodes_of(STRING_TEMPLATE) {
            let starts = node
                .tokens()
                .find(|t| matches!(t.kind(), STRING_CONTENT | STRING_LITERAL))
                .is_some_and(|t| token_text(t).trim_start_matches('"').starts_with("redirect:"));
            let returned = node.parent().is_some_and(|p| p.kind() == RETURN_EXPR || p.kind() == FUN_DECL);
            if starts && returned {
                report_input(cx, &scopes, node, "the redirect target", note);
            }
        }
    }
}

impl Rule for RequestUrlFetched {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !may_have_requests(cx) {
            return;
        }
        let scopes = Scopes::of(cx);
        let note = "fetch only addresses the server chose, or check the host against a list";
        let wanted = [
            "URL",
            "get",
            "post",
            "put",
            "delete",
            "patch",
            "head",
            "request",
            "getForObject",
            "getForEntity",
            "postForObject",
            "postForEntity",
            "exchange",
            "url",
        ];
        for call in calls_named(cx, &wanted) {
            let Some(&target) = call.args().first() else { continue };
            let fetched = match call.name().unwrap_or("") {
                "URL" => call.callee.kind() == NAME_REF && opened(call.node),
                "getForObject" | "getForEntity" | "postForObject" | "postForEntity" | "exchange" => true,
                "url" => call.receiver().is_some_and(|r| text(r).contains("Builder")),
                _ => call.receiver().is_some_and(|r| {
                    let r = unparen(r);
                    matches!(r.kind(), NAME_REF | DOT_EXPR)
                        && r.last_token()
                            .is_some_and(|t| token_text(t).to_ascii_lowercase().ends_with("client"))
                }),
            };
            if fetched && !fixed_host(&scopes, target) {
                report_input(cx, &scopes, target, "the address", note);
            }
        }
    }
}

/// Whether `URL(...)` is opened or read right away.
fn opened(url: SyntaxNode<'_>) -> bool {
    let Some(dot) = url.parent().filter(|p| p.kind() == DOT_EXPR) else { return false };
    dot.last_token().is_some_and(|t| {
        matches!(token_text(t), "openConnection" | "openStream" | "readText" | "readBytes" | "content")
    })
}

/// Whether a `File` made from a path is only asked for a part of its name, as
/// `File(path).parent` or `File(path).name`, which touches no file.
fn names_only(file: SyntaxNode<'_>) -> bool {
    file.parent().filter(|p| p.kind() == DOT_EXPR).is_some_and(|dot| {
        dot.first_child().is_some_and(|f| f.id() == file.id())
            && dot.last_token().is_some_and(|t| {
                matches!(token_text(t), "parent" | "name" | "extension" | "nameWithoutExtension" | "path")
            })
    })
}

/// Whether an address is a string whose scheme and host are written out before the
/// request value, as `"https://api.example.com${call.request.uri}"`: the value then picks
/// a path on a host the server chose.
fn fixed_host(scopes: &Scopes<'_>, target: SyntaxNode<'_>) -> bool {
    let target = unparen(target);
    if target.kind() != STRING_TEMPLATE {
        return false;
    }
    let written = text(target);
    let start = target.text_range().start;
    for part in target.children().filter(|c| matches!(c.kind(), SHORT_TEMPLATE | LONG_TEMPLATE)) {
        if part.children().any(|e| request_value(scopes, e).is_some()) {
            // Input decides the host when nothing but the scheme, or nothing at all, comes
            // before it.
            let offset = usize::try_from(part.text_range().start - start).unwrap_or(0);
            let before = written.get(..offset).unwrap_or("").trim_start_matches('"');
            return !(before.is_empty() || before.ends_with("://") || before.ends_with('@'));
        }
    }
    false
}
