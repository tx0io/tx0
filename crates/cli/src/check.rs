//! `tx0 check`, and the checking that the servers share with it.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::thread;

use tx0_check::{Checker, Report, Request};
use tx0_config::Config;
use tx0_diagnostics::Finding;
use tx0_store::{Config as StoreConfig, SegmentStore};

use crate::{Context, Error, refreshed, timed};

pub(crate) const CONFIG_FILE: &str = "tx0.toml";

/// The packs and rules that ship with tx0.
pub(crate) fn checker() -> Checker {
    Checker::new(vec![tx0_go_rules::pack()])
}

/// Everything a check of a tree produced, with the texts of the files that have findings.
pub(crate) struct Checked {
    pub(crate) report: Report,
    /// Findings and problems with suppressions, sorted.
    pub(crate) all: Vec<Finding>,
    pub(crate) texts: BTreeMap<String, String>,
}

impl Checked {
    pub(crate) fn sources(&self) -> tx0_diagnostics::Sources<'_> {
        self.texts.iter().map(|(p, t)| (p.as_str(), t.as_str())).collect()
    }
}

/// Checks the tree at `root`: refreshes its index, reads `tx0.toml`, and uses the cache when
/// no other process holds it.
pub(crate) fn check_tree(root: &Path, checker: &Checker, context: &Context) -> Result<Checked, Error> {
    let config = load_config(root, checker)?;
    let (index, _) = refreshed(root, context)?;
    // One process at a time may write the cache. If another holds it, check without it.
    let cache = SegmentStore::open(&context.cache.join("store"), StoreConfig::default()).ok();
    let request = Request {
        root,
        files: index.entries(),
        config: &config,
        cache: cache.as_ref(),
        today: context.today,
        threads: thread::available_parallelism().map_or(1, usize::from),
        tool_version: env!("CARGO_PKG_VERSION"),
    };
    let report =
        timed(context, "check", || checker.check(&request)).map_err(|e| Error::Io(root.to_owned(), e))?;
    if let Some(cache) = &cache {
        let _ = cache.sync();
    }
    let mut all = report.findings.clone();
    all.extend(report.problems.iter().cloned());
    tx0_diagnostics::sort_findings(&mut all);
    let paths: BTreeSet<&str> = all.iter().map(|f| f.path.as_str()).collect();
    let texts = paths
        .into_iter()
        .filter_map(|path| Some((path.to_owned(), fs::read_to_string(root.join(path)).ok()?)))
        .collect();
    Ok(Checked { report, all, texts })
}

pub(crate) fn run(root: &Path, format: &str, context: &Context, out: &mut dyn Write) -> Result<(), Error> {
    if !["human", "json", "sarif"].contains(&format) {
        return Err(Error::Usage(format!("unknown format `{format}`, expected human, json or sarif")));
    }
    let checked = check_tree(root, &checker(), context)?;
    let sources = checked.sources();
    let rendered = match format {
        "json" => tx0_diagnostics::json_lines(&checked.all, &sources),
        "sarif" => tx0_diagnostics::sarif(&checked.all, &sources, env!("CARGO_PKG_VERSION")) + "\n",
        _ => tx0_diagnostics::human(&checked.all, &sources),
    };
    let output = |e| Error::Io(PathBuf::from("<output>"), e);
    out.write_all(rendered.as_bytes()).map_err(output)?;

    let report = &checked.report;
    if format == "human" {
        writeln!(
            out,
            "{} findings in {} files; {} files checked, {} from the cache, {} findings suppressed",
            checked.all.len(),
            checked.texts.len(),
            report.checked,
            report.cached,
            report.suppressed
        )
        .map_err(output)?;
        for path in &report.with_syntax_errors {
            writeln!(out, "note: {path} has syntax errors; its findings may be incomplete")
                .map_err(output)?;
        }
        for path in &report.unreadable {
            writeln!(out, "note: {path} is not valid UTF-8 and was not checked").map_err(output)?;
        }
    }
    if checked.all.is_empty() { Ok(()) } else { Err(Error::Findings(checked.all.len())) }
}

pub(crate) fn load_config(root: &Path, checker: &Checker) -> Result<Config, Error> {
    let path = root.join(CONFIG_FILE);
    let text = match fs::read_to_string(&path) {
        Ok(text) => text,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(Config::default()),
        Err(error) => return Err(Error::Io(path, error)),
    };
    let config = Config::parse(&text)
        .map_err(|errors| Error::Config(path.clone(), errors.iter().map(ToString::to_string).collect()))?;
    let problems = config.check(checker.catalog());
    if problems.is_empty() {
        Ok(config)
    } else {
        Err(Error::Config(path, problems.iter().map(ToString::to_string).collect()))
    }
}
