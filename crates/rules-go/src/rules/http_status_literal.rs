use tx0_config::{Level, RuleInfo, Tier};
use tx0_diagnostics::Applicability;
use tx0_go::kind::CALL_EXPR;
use tx0_rule::{Context, Rule, Triggers, replace};

use super::info;
use crate::scope::{self, Scopes};
use crate::syntax::{arguments, called, import_name, int_value, method_call};

/// `w.WriteHeader(404)`: `net/http` names every status code, as `http.StatusNotFound`,
/// which reads as what it means and cannot be mistyped as another valid number.
///
/// Reported are integer literals of known status codes given to a method `WriteHeader`,
/// as the code of `http.Error` or `http.Redirect`, in a file that imports `net/http`. The
/// fix writes the constant, which has the same value, so it is safe when the file imports
/// `net/http` under a name that can be used.
pub(crate) struct HttpStatusLiteral(RuleInfo);

impl HttpStatusLiteral {
    pub(crate) fn new() -> Self {
        Self(info(
            "http-status-literal",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "an HTTP status is written as a number instead of the constant `net/http` defines for it",
        ))
    }
}

impl Default for HttpStatusLiteral {
    fn default() -> Self {
        Self::new()
    }
}

const STATUSES: [(u64, &str); 22] = [
    (200, "StatusOK"),
    (201, "StatusCreated"),
    (202, "StatusAccepted"),
    (204, "StatusNoContent"),
    (301, "StatusMovedPermanently"),
    (302, "StatusFound"),
    (303, "StatusSeeOther"),
    (304, "StatusNotModified"),
    (307, "StatusTemporaryRedirect"),
    (308, "StatusPermanentRedirect"),
    (400, "StatusBadRequest"),
    (401, "StatusUnauthorized"),
    (403, "StatusForbidden"),
    (404, "StatusNotFound"),
    (405, "StatusMethodNotAllowed"),
    (409, "StatusConflict"),
    (410, "StatusGone"),
    (429, "StatusTooManyRequests"),
    (500, "StatusInternalServerError"),
    (501, "StatusNotImplemented"),
    (502, "StatusBadGateway"),
    (503, "StatusServiceUnavailable"),
];

impl Rule for HttpStatusLiteral {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[CALL_EXPR]).imports(&["net/http"])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let tree = cx.tree();
        if !scope::imports(tree, b"net/http") {
            return;
        }
        let package = import_name(tree, b"net/http");
        let scopes = Scopes::of(cx);
        for call in cx.nodes_of(CALL_EXPR) {
            let args = arguments(call);
            let code = match called(&scopes, call) {
                Some((b"net/http", b"Error")) => args.get(2),
                Some((b"net/http", b"Redirect")) => args.get(3),
                Some(_) => continue,
                None => match method_call(call) {
                    Some((_, b"WriteHeader")) if args.len() == 1 => args.first(),
                    _ => continue,
                },
            };
            let Some(code) = code.copied() else { continue };
            let Some(value) = int_value(code) else { continue };
            let Some((_, name)) = STATUSES.iter().find(|(v, _)| *v == value) else { continue };
            let mut report = cx.report(code, format!("the status {value} has the name `http.{name}`"));
            if let Some(package) = &package {
                report = report.fix(
                    Applicability::Safe,
                    format!("write `{package}.{name}`"),
                    vec![replace(code, format!("{package}.{name}"))],
                );
            }
            report.emit();
        }
    }
}
