use tx0_config::{Level, RuleInfo, Tier};
use tx0_go::kind::CALL_EXPR;
use tx0_rule::{Context, Rule};

use super::info;
use crate::request::{RequestValues, Web};
use crate::scope::{self, Scopes, Target};
use crate::syntax::{arguments, method_call, unparen};

/// `template.New("page").Parse(r.FormValue("layout"))`: the text of a template comes from
/// the request, so the client writes the template actions itself. With `text/template` it
/// can print any field or call any method of the data passed to `Execute`; with either
/// package it can call the functions of the template's `FuncMap`. Templates come from the
/// program; values from the request belong in the data.
///
/// Reported is the argument of a method `Parse` in a file that imports `text/template` or
/// `html/template`, when it holds a request value as described for the request values of
/// the pack. The receiver is a value, such as `template.New("x")` or a variable, not a
/// package.
pub(crate) struct RequestValueParsedAsTemplate(RuleInfo);

impl RequestValueParsedAsTemplate {
    pub(crate) fn new() -> Self {
        Self(info(
            "request-value-parsed-as-template",
            Tier::Recommended,
            Level::Warning,
            &["security", "cwe-1336"],
            "the text of a template is taken from an HTTP request",
        ))
    }
}

impl Default for RequestValueParsedAsTemplate {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for RequestValueParsedAsTemplate {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let tree = cx.tree();
        if !scope::imports(tree, b"text/template") && !scope::imports(tree, b"html/template") {
            return;
        }
        if !scope::imports(tree, b"net/http") && !Web::of(tree).any() {
            return;
        }
        let scopes = Scopes::of(cx);
        let values = RequestValues::of(cx);
        for call in cx.nodes_of(CALL_EXPR) {
            let Some((receiver, b"Parse")) = method_call(call) else { continue };
            if matches!(scopes.resolve(unparen(receiver)), Target::Import(_)) {
                continue;
            }
            let [text] = arguments(call)[..] else { continue };
            if values.holds(&scopes, text) {
                cx.report(text, "the template is parsed from text taken from the request")
                    .note("parse templates from the program and pass request values as data")
                    .emit();
            }
        }
    }
}
