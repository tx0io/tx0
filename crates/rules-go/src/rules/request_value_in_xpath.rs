use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use crate::request::{Arg, sinks};

/// `xmlquery.Find(doc, "//user[name='"+r.FormValue("name")+"']")`: a value from the
/// request becomes part of an `XPath` expression, so a quote in it ends the literal and the
/// client can widen the query to nodes it was not meant to see, such as every user. A
/// value is compared through a variable bound outside the expression, or checked against
/// a strict pattern before it is used.
///
/// The expression is the argument of `Compile`, `MustCompile` and `Select` of
/// `github.com/antchfx/xpath`, of `Parse` and `MustParse` of goxpath, and the second
/// argument of `Find`, `FindOne`, `Query` and `QueryAll` of `xmlquery` and `htmlquery`.
/// It holds a request value as described for the request values of the pack.
pub(crate) struct RequestValueInXpath(RuleInfo);

impl RequestValueInXpath {
    pub(crate) fn new() -> Self {
        Self(info(
            "request-value-in-xpath",
            Tier::Recommended,
            Level::Warning,
            &["security", "cwe-643"],
            "an `XPath` expression is built from a value taken from an HTTP request",
        ))
    }
}

impl Default for RequestValueInXpath {
    fn default() -> Self {
        Self::new()
    }
}

const FUNCTIONS: [(&[u8], &[u8], Arg); 13] = [
    (b"github.com/antchfx/xpath", b"Compile", Arg::At(0)),
    (b"github.com/antchfx/xpath", b"MustCompile", Arg::At(0)),
    (b"github.com/antchfx/xpath", b"Select", Arg::At(1)),
    (b"github.com/ChrisTrenkamp/goxpath", b"Parse", Arg::At(0)),
    (b"github.com/ChrisTrenkamp/goxpath", b"MustParse", Arg::At(0)),
    (b"github.com/antchfx/xmlquery", b"Find", Arg::At(1)),
    (b"github.com/antchfx/xmlquery", b"FindOne", Arg::At(1)),
    (b"github.com/antchfx/xmlquery", b"Query", Arg::At(1)),
    (b"github.com/antchfx/xmlquery", b"QueryAll", Arg::At(1)),
    (b"github.com/antchfx/htmlquery", b"Find", Arg::At(1)),
    (b"github.com/antchfx/htmlquery", b"FindOne", Arg::At(1)),
    (b"github.com/antchfx/htmlquery", b"Query", Arg::At(1)),
    (b"github.com/antchfx/htmlquery", b"QueryAll", Arg::At(1)),
];

impl Rule for RequestValueInXpath {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for (arg, function) in sinks(cx, &FUNCTIONS) {
            cx.report(arg, format!("`{function}` is given an expression built from the request"))
                .note("keep the value out of the expression, or check it against a strict pattern first")
                .emit();
        }
    }
}
