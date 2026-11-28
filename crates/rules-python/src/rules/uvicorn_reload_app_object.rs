use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::{LITERAL, STRING_LIT};
use tx0_rule::{Context, Rule};

use crate::api::{Args, Keyword, calls_named, keyword_constant};
use crate::syntax::unparen;

use super::info;

/// To reload on changes or to start worker processes, uvicorn imports the application again
/// in each process, so it needs `"module:app"` rather than the object; with an object it
/// prints a warning and exits. Passing the import string makes both options work.
pub(crate) struct UvicornReloadAppObject(RuleInfo);

impl UvicornReloadAppObject {
    pub(crate) fn new() -> Self {
        Self(info(
            "uvicorn-reload-app-object",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "`uvicorn.run` is given the application object together with `reload` or `workers`, which need an import string",
        ))
    }
}

impl Default for UvicornReloadAppObject {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for UvicornReloadAppObject {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("uvicorn") {
            return;
        }
        let mut scopes = None;
        for (call, _) in calls_named(cx, &mut scopes, &["uvicorn.run"]) {
            let Some(args) = Args::of(call) else { continue };
            let Some(app) = args.get(0, "app").map(unparen) else { continue };
            if app.kind() == STRING_LIT {
                continue;
            }
            let reload = args.keyword("reload").is_some_and(|v| keyword_constant(v) != Some(Keyword::False));
            let workers = args.keyword("workers").is_some_and(|v| {
                let v = unparen(v);
                !(v.kind() == LITERAL && matches!(v.text(), b"1" | b"None"))
            });
            if reload || workers {
                cx.report(app, "with `reload` or `workers`, uvicorn needs the app as an import string")
                    .emit();
            }
        }
    }
}
