//! `tx0 coverage` and the `coverage` tool: line coverage from the reports of test tools,
//! overall and on new code.

use std::io::Write;

use tx0_json::Value;
use tx0_quality::coverage::{self, Loaded};

use crate::check::{Tree, checker};
use crate::{Context, Error, Target, refreshed, take_all, take_flag, take_text, take_value};

/// What new code is compared with: a revision, and whether it is the last commit.
pub(crate) type Since = (String, bool);

/// Takes `--changed` or `--since REV`.
pub(crate) fn take_since(args: &mut Vec<&str>) -> Result<Option<Since>, Error> {
    let changed = take_flag(args, "--changed");
    match (changed, take_text(args, "--since")?) {
        (true, Some(_)) => Err(Error::Usage("--changed and --since exclude each other".into())),
        (true, None) => Ok(Some(("HEAD".to_owned(), true))),
        (false, revision) => Ok(revision.map(|r| (r.to_owned(), false))),
    }
}

/// The reports given on the command line, else those of `tx0.toml`.
pub(crate) fn reports(tree: &Tree<'_>, given: &[&str]) -> Vec<String> {
    if given.is_empty() {
        tree.config.coverage.reports.clone()
    } else {
        given.iter().map(|s| (*s).to_owned()).collect()
    }
}

/// Reads and maps the reports, or `None` when there are none.
pub(crate) fn load(tree: &Tree<'_>, reports: &[String]) -> Result<Option<Loaded>, Error> {
    if reports.is_empty() {
        return Ok(None);
    }
    let (index, _) = refreshed(&tree.root, tree.context)?;
    let paths: Vec<&str> = index.entries().iter().map(|e| e.path.as_str()).collect();
    coverage::load(&tree.root, reports, &paths).map(Some).map_err(Error::Invalid)
}

/// `tx0 coverage`.
pub(crate) fn run(args: &[&str], context: &Context, out: &mut dyn Write) -> Result<(), Error> {
    let mut args = args.to_vec();
    let json = match take_text(&mut args, "--format")?.unwrap_or("human") {
        "human" => false,
        "json" => true,
        other => return Err(Error::Usage(format!("unknown format `{other}`, expected human or json"))),
    };
    let given = take_all(&mut args, "--coverage")?;
    let since = take_since(&mut args)?;
    let top = take_value(&mut args, "--top")?.unwrap_or(10);
    let root = take_text(&mut args, "--root")?;
    let target = Target::find(&crate::paths(&args)?, root)?;
    let rules = checker();
    let tree = Tree::open(&target.root, &rules, context, &crate::check::Choice::default())?;
    let text = report(&tree, &given, since.as_ref(), top, json).map_err(Error::Invalid)?;
    out.write_all(text.as_bytes()).map_err(Error::output)
}

fn report(
    tree: &Tree<'_>,
    given: &[&str],
    since: Option<&Since>,
    top: usize,
    json: bool,
) -> Result<String, String> {
    let (text, value) = both(tree, given, since, top, &CLI_WORDS)?;
    Ok(if json { value.to_json() + "\n" } else { text })
}

/// How the command line or the tool names its inputs in messages.
struct Words {
    /// How to give a report.
    reports: &'static str,
    /// How `--changed` and `--since` are named.
    changed: &'static str,
    since: &'static str,
}

const CLI_WORDS: Words = Words { reports: "--coverage FILE", changed: "--changed", since: "--since" };
const TOOL_WORDS: Words = Words {
    reports: "the parameter `reports` (paths relative to the root)",
    changed: "`changed`",
    since: "`since`",
};

/// The report as text and as JSON.
fn both(
    tree: &Tree<'_>,
    given: &[&str],
    since: Option<&Since>,
    top: usize,
    words: &Words,
) -> Result<(String, Value), String> {
    let reports = reports(tree, given);
    let loaded = load(tree, &reports).map_err(|e| e.to_string())?.ok_or_else(|| {
        format!(
            "no coverage report; give one with {} or list them in [coverage] reports of tx0.toml",
            words.reports
        )
    })?;
    let on_new = match since {
        Some((revision, head)) => {
            let lines = crate::newcode::new_lines(&tree.root, revision, *head).map_err(|e| {
                if *head {
                    format!("{}: {e}", words.changed)
                } else {
                    format!("{} {revision}: {e}", words.since)
                }
            })?;
            Some((revision.as_str(), coverage::on_new_code(&loaded.mapped, &lines)))
        }
        None => None,
    };
    let new = on_new.as_ref().map(|(r, n)| (*r, n));
    Ok((coverage::human(&loaded, new, top), coverage::value(&loaded, new)))
}

/// The `coverage` tool.
pub(crate) fn tool(
    tree: &Tree<'_>,
    reports: &[String],
    since: Option<&Since>,
    top: Option<usize>,
) -> Result<(String, Value), String> {
    let given: Vec<&str> = reports.iter().map(String::as_str).collect();
    both(tree, &given, since, top.unwrap_or(10), &TOOL_WORDS)
}

pub(crate) const COVERAGE_INPUT: &str = r#"{"type":"object","properties":{
"reports":{"type":"array","items":{"type":"string"},"description":"lcov, Cobertura or JaCoCo reports, relative to the root; by default those in [coverage] of tx0.toml"},
"changed":{"type":"boolean","description":"also the coverage of the lines changed and not yet committed"},
"since":{"type":"string","description":"also the coverage of the lines changed since this git revision, such as main"},
"top":{"type":"integer","minimum":0,"description":"how many of the least covered files to list (default 10)"}}}"#;
