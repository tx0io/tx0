//! `tx0 check`.

use std::collections::BTreeMap;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::thread;

use tx0_check::{Checker, Request};
use tx0_config::Config;
use tx0_store::{Config as StoreConfig, SegmentStore};

use crate::{Context, Error, refreshed, timed};

const CONFIG_FILE: &str = "tx0.toml";

pub(crate) fn run(root: &Path, format: &str, context: &Context, out: &mut dyn Write) -> Result<(), Error> {
    if !["human", "json", "sarif"].contains(&format) {
        return Err(Error::Usage(format!("unknown format `{format}`, expected human, json or sarif")));
    }
    let checker = Checker::new(vec![tx0_go_rules::pack()]);
    let config = load_config(root, &checker)?;
    let (index, _) = refreshed(root, context)?;

    // One process at a time may write the cache. If another holds it, check without it.
    let cache = SegmentStore::open(&context.cache.join("store"), StoreConfig::default()).ok();
    let threads = thread::available_parallelism().map_or(1, usize::from);
    let request = Request {
        root,
        files: index.entries(),
        config: &config,
        cache: cache.as_ref(),
        today: context.today,
        threads,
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
    let texts: BTreeMap<String, String> = all
        .iter()
        .map(|f| f.path.as_str())
        .collect::<std::collections::BTreeSet<_>>()
        .into_iter()
        .filter_map(|path| Some((path.to_owned(), fs::read_to_string(root.join(path)).ok()?)))
        .collect();
    let sources = texts.iter().map(|(p, t)| (p.as_str(), t.as_str())).collect();
    let rendered = match format {
        "json" => tx0_diagnostics::json_lines(&all, &sources),
        "sarif" => tx0_diagnostics::sarif(&all, &sources, env!("CARGO_PKG_VERSION")) + "\n",
        _ => tx0_diagnostics::human(&all, &sources),
    };
    let output = |e| Error::Io(PathBuf::from("<output>"), e);
    out.write_all(rendered.as_bytes()).map_err(output)?;

    if format == "human" {
        let files = all.iter().map(|f| f.path.as_str()).collect::<std::collections::BTreeSet<_>>().len();
        writeln!(
            out,
            "{} findings in {files} files; {} files checked, {} from the cache, {} findings suppressed",
            all.len(),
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
    if all.is_empty() { Ok(()) } else { Err(Error::Findings(all.len())) }
}

fn load_config(root: &Path, checker: &Checker) -> Result<Config, Error> {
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
