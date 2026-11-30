//! `tx0 metrics`, duplicated code as findings of `tx0 check`, and the same reports as tools
//! for agents. The work is done in
//! `tx0-quality`; this module reads the command line and the tool arguments.

use std::io::Write;

use tx0_config::Level;
use tx0_diagnostics::{Finding, Severity};
use tx0_json::Value;
use tx0_quality::duplication::Duplication;
use tx0_quality::metrics_report::{self, Options as MetricsOptions, Sort};
use tx0_quality::{Measured, Project};

use crate::check::{Tree, checker};
use crate::{Context, Error, Target, refreshed, take_flag, take_text, take_value, timed};

/// The refreshed files of a tree and how to measure them.
pub(crate) struct Measuring<'a> {
    pub(crate) tree: &'a Tree<'a>,
    pub(crate) files: Vec<tx0_index::Entry>,
}

impl<'a> Measuring<'a> {
    pub(crate) fn new(tree: &'a Tree<'a>) -> Result<Self, Error> {
        let (index, _) = refreshed(&tree.root, tree.context)?;
        Ok(Self { tree, files: index.entries().to_vec() })
    }

    pub(crate) fn project(&self) -> Project<'_> {
        Project {
            root: &self.tree.root,
            files: &self.files,
            config: &self.tree.config,
            packs: self.tree.checker.packs(),
            cache: self.tree.cache(),
            build: crate::BUILD,
            threads: tx0_parallel::threads(),
        }
    }

    pub(crate) fn measure(&self, scope: &[String]) -> Result<Measured, Error> {
        timed(self.tree.context, "measure", || self.project().measure(scope))
            .map_err(|e| Error::Io(self.tree.root.clone(), e))
    }

    pub(crate) fn duplication(&self, measured: &Measured) -> Result<Duplication, Error> {
        timed(self.tree.context, "duplication", || self.project().duplication(measured))
            .map_err(|e| Error::Io(self.tree.root.clone(), e))
    }
}

/// The findings of duplicated code within `scope`, when `[duplicates]` asks for them. The
/// whole tree is searched, so a copy in `scope` of code elsewhere is found.
pub(crate) fn duplicate_findings(
    tree: &Tree<'_>,
    files: &[tx0_index::Entry],
    scope: &[String],
) -> Result<Vec<Finding>, Error> {
    let config = &tree.config.duplicates;
    if !config.reported() {
        return Ok(Vec::new());
    }
    let measuring = Measuring { tree, files: files.to_vec() };
    let measured = measuring.measure(&[])?;
    let duplication = measuring.duplication(&measured)?;
    let severity = match config.level {
        Level::Error => Severity::Error,
        Level::Note => Severity::Note,
        Level::Warning | Level::Off => Severity::Warning,
    };
    Ok(tx0_quality::duplication::findings(&duplication, &tree.root, severity, scope))
}

fn metrics_options(args: &mut Vec<&str>) -> Result<MetricsOptions, Error> {
    let mut options = MetricsOptions::default();
    if let Some(top) = take_value(args, "--top")? {
        options.top = top;
    }
    if let Some(sort) = take_text(args, "--sort")? {
        options.sort = Sort::parse(sort).ok_or_else(|| {
            Error::Usage(format!("unknown order `{sort}`, expected complexity, nesting, length or params"))
        })?;
    }
    Ok(options)
}

/// `tx0 metrics [PATH...]`.
pub(crate) fn metrics(args: &[&str], context: &Context, out: &mut dyn Write) -> Result<(), Error> {
    let mut args = args.to_vec();
    let json = match take_text(&mut args, "--format")?.unwrap_or("human") {
        "human" => false,
        "json" => true,
        other => return Err(Error::Usage(format!("unknown format `{other}`, expected human or json"))),
    };
    let options = metrics_options(&mut args)?;
    let files = take_flag(&mut args, "--files");
    let root = take_text(&mut args, "--root")?;
    let target = Target::find(&crate::paths(&args)?, root)?;
    let rules = checker();
    let tree = Tree::open(&target.root, &rules, context, &crate::check::Choice::default())?;
    let measuring = Measuring::new(&tree)?;
    let measured = measuring.measure(&target.scope)?;
    let duplication = measuring.duplication(&measured)?;
    let text = if json {
        let mut text = metrics_report::value(&measured, Some(&duplication), options, true).to_json();
        text.push('\n');
        text
    } else {
        let mut text = metrics_report::human(&measured, Some(&duplication), options);
        if files {
            text.push('\n');
            text.push_str(&metrics_report::files_table(&measured));
        }
        text
    };
    out.write_all(text.as_bytes()).map_err(Error::output)
}

/// The `metrics` tool: totals and ranked functions for the tree or some paths, with every
/// file when paths are given.
pub(crate) fn metrics_tool(
    tree: &Tree<'_>,
    scope: &[String],
    top: Option<usize>,
    sort: Option<&str>,
    max_files: Option<usize>,
) -> Result<(String, Value), String> {
    let mut options = MetricsOptions::default();
    if let Some(top) = top {
        options.top = top;
    }
    if let Some(sort) = sort {
        options.sort = Sort::parse(sort).ok_or_else(|| {
            format!("unknown order `{sort}`, expected complexity, nesting, length or params")
        })?;
    }
    let measuring = Measuring::new(tree).map_err(|e| e.to_string())?;
    let measured = measuring.measure(scope).map_err(|e| e.to_string())?;
    let duplication = measuring.duplication(&measured).map_err(|e| e.to_string())?;
    let text = metrics_report::human(&measured, Some(&duplication), options);
    let value = metrics_report::compact_value(
        &measured,
        Some(&duplication),
        options,
        !scope.is_empty(),
        max_files.unwrap_or(METRICS_FILES),
    );
    Ok((text, value))
}

/// Files the `metrics` tool lists with paths, by default.
const METRICS_FILES: usize = 50;

pub(crate) const METRICS_INPUT: &str = r#"{"type":"object","properties":{
"paths":{"type":"array","items":{"type":"string"},"description":"files or directories to measure, relative to the root; all when missing. With paths, the files are listed with their totals"},
"top":{"type":"integer","minimum":0,"description":"how many functions to list, ranked, and how many duplicated runs (default 10); this is the only list of functions, so give one file as path to see its functions"},
"max_files":{"type":"integer","minimum":0,"description":"with paths, how many files to list (default 50)"},
"sort":{"type":"string","enum":["complexity","nesting","length","params"],"description":"what functions are ranked by (default complexity)"}}}"#;
