use tx0_config::{Level, RuleInfo, Tier};
use tx0_diagnostics::Applicability;
use tx0_rule::{Context, ProjectFile, Rule};
use tx0_syntax::SyntaxToken;
use tx0_ts::kind::{EXPORT_DECL, IMPORT_DECL, STRING};

use super::{calls, info, shape};
use crate::syntax::string_value;

/// `import fs from "fs"` could also load a package named `fs` from `node_modules` in a
/// bundler or another runtime; `"node:fs"` names the built-in module unmistakably and
/// tells the reader it is part of Node.
///
/// Reported are imports, re-exports and `require` calls of the modules that Node has
/// built in, by their bare names. The fix adds the `node:` prefix; it is unsafe, since
/// older Node versions and some bundlers do not accept it.
///
/// Not reported in a file whose `package.json` names an older Node in `engines.node`:
/// `require("node:...")` works from Node 14.18 and 16.
pub(crate) struct NodeBuiltinWithoutProtocol(RuleInfo);

impl NodeBuiltinWithoutProtocol {
    pub(crate) fn new() -> Self {
        Self(info(
            "node-builtin-without-protocol",
            Tier::All,
            Level::Warning,
            &["style"],
            "a module that Node has built in is loaded by its bare name, without `node:`",
        ))
    }
}

impl Default for NodeBuiltinWithoutProtocol {
    fn default() -> Self {
        Self::new()
    }
}

/// The built-in modules of Node, sorted.
const BUILTINS: [&str; 42] = [
    "assert",
    "async_hooks",
    "buffer",
    "child_process",
    "cluster",
    "console",
    "constants",
    "crypto",
    "dgram",
    "diagnostics_channel",
    "dns",
    "domain",
    "events",
    "fs",
    "fs/promises",
    "http",
    "http2",
    "https",
    "inspector",
    "module",
    "net",
    "os",
    "path",
    "perf_hooks",
    "process",
    "punycode",
    "querystring",
    "readline",
    "repl",
    "stream",
    "stream/promises",
    "string_decoder",
    "timers",
    "tls",
    "trace_events",
    "tty",
    "url",
    "util",
    "v8",
    "vm",
    "worker_threads",
    "zlib",
];

impl Rule for NodeBuiltinWithoutProtocol {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn project_file(&self) -> Option<ProjectFile> {
        Some(crate::version::PACKAGE)
    }

    fn check(&self, cx: &mut Context<'_>) {
        if crate::version::node_protocol_missing(cx) {
            return;
        }
        let mut sources: Vec<SyntaxToken<'_>> = cx
            .nodes_of(IMPORT_DECL)
            .chain(cx.nodes_of(EXPORT_DECL))
            .filter_map(|d| d.child_token(STRING))
            .collect();
        for call in calls::named(cx, &["require"]) {
            if calls::receiver(call).is_none() {
                sources.extend(
                    calls::args(call)
                        .first()
                        .copied()
                        .and_then(tx0_syntax::SyntaxNode::first_token)
                        .filter(|t| t.kind() == STRING),
                );
            }
        }
        sources.sort_by_key(|t| t.text_range().start);
        for source in sources {
            let Some(module) = string_value(source.text()) else { continue };
            if BUILTINS.binary_search(&module.as_str()).is_err() {
                continue;
            }
            let Some(quote) = source.text().get(..1) else { continue };
            let quote = String::from_utf8_lossy(quote).into_owned();
            let replacement = format!("{quote}node:{module}{quote}");
            let span = shape::span_of(source);
            cx.report_span(
                span,
                crate::symbol(source.parent()),
                format!("`{module}` is built in; load it as `node:{module}`"),
            )
            .fix(
                Applicability::Unsafe,
                format!("load `node:{module}`"),
                vec![tx0_diagnostics::Edit { span, replacement }],
            )
            .emit();
        }
    }
}
