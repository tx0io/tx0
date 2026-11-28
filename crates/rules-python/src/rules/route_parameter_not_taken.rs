use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::IDENT;
use tx0_rule::{Context, Rule};

use crate::api::{Args, keyword};
use crate::defs::Params;
use crate::syntax::{string_value, unparen};
use crate::web::{Framework, routes};

use super::info;

/// Flask passes each `<name>` of a route path to the view as a keyword argument, and calls a
/// view without that parameter with an error; `FastAPI` reads `{name}` into the parameter of
/// that name and otherwise drops the value. Handlers with `**kwargs`, `FastAPI` dependencies or
/// paths that are not literals are left alone.
pub(crate) struct RouteParameterNotTaken(RuleInfo);

impl RouteParameterNotTaken {
    pub(crate) fn new() -> Self {
        Self(info(
            "route-parameter-not-taken",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "a route path names a parameter that the handler function does not take",
        ))
    }
}

impl Default for RouteParameterNotTaken {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for RouteParameterNotTaken {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains('<') && !cx.text().contains('{') {
            return;
        }
        for route in routes(cx) {
            let Some(path) =
                Args::of(route.call).and_then(|a| a.get(0, "path").or_else(|| a.keyword("rule")))
            else {
                continue;
            };
            let Some(value) = string_value(unparen(path)).and_then(|v| String::from_utf8(v.value).ok())
            else {
                continue;
            };
            let Some(params) = Params::of(route.def) else { continue };
            if params.double_star.is_some() || keyword(route.call, b"dependencies").is_some() {
                continue;
            }
            if route.def.text().windows(7).any(|w| w == b"Depends") {
                continue;
            }
            let taken: Vec<&[u8]> = params
                .positional
                .iter()
                .chain(&params.keyword_only)
                .filter_map(|p| p.child_token(IDENT).map(tx0_syntax::SyntaxToken::text))
                .collect();
            let names = match route.framework {
                Framework::Flask => between(&value, '<', '>')
                    .into_iter()
                    .map(|n| n.rsplit(':').next().unwrap_or(n).to_owned())
                    .collect::<Vec<_>>(),
                Framework::FastApi => between(&value, '{', '}')
                    .into_iter()
                    .map(|n| n.split(':').next().unwrap_or(n).to_owned())
                    .collect(),
            };
            let identifier = |n: &str| {
                n.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
                    && n.bytes().next().is_some_and(|b| !b.is_ascii_digit())
            };
            if names.iter().any(|n| !identifier(n)) {
                continue;
            }
            if let Some(missing) = names.iter().find(|n| !taken.contains(&n.as_bytes())) {
                cx.report(
                    path,
                    format!("the path names `{missing}`, but the handler takes no such parameter"),
                )
                .emit();
            }
        }
    }
}

/// The texts between each `open` and the next `close` of a path.
fn between(path: &str, open: char, close: char) -> Vec<&str> {
    let mut found = Vec::new();
    let mut rest = path;
    while let Some(start) = rest.find(open) {
        let Some(len) = rest[start + 1..].find(close) else { break };
        let name = rest[start + 1..start + 1 + len].trim();
        if !name.is_empty() {
            found.push(name);
        }
        rest = &rest[start + 1 + len..];
    }
    found
}
