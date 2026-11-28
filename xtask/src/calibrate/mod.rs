//! `cargo xtask calibrate`: which rules belong in which tier, decided on a corpus of real
//! projects rather than on the few trees a rule was written against.
//!
//! ```text
//! cargo xtask calibrate fetch [--lang L]... [--jobs N] [--budget-gb N]
//! cargo xtask calibrate run [--lang L]... [--binary PATH] [--jobs N] [--cost]
//! cargo xtask calibrate sample [--rule ID]... [--tier T] [--candidates] [-n N] [--seed S] [--out FILE]
//! cargo xtask calibrate record FILE...
//! cargo xtask calibrate report [--check]
//! cargo xtask calibrate certainty [--check] [--out FILE]
//! cargo xtask calibrate --validate [--count N] [--binary PATH] [--timeout SECONDS]
//! ```
//!
//! The corpus is listed in `docs/calibration/corpus.tsv`: projects pinned at a commit, each
//! fetched as a tarball into `$TX0_CALIB/<lang>/<name>` (`~/.cache/tx0-calib` by default),
//! or linked from a tree that is already on the machine. `run` checks every project at tier
//! `all` with a release build and keeps the findings; it reuses a project's results while
//! neither the binary nor the project changed. `sample` writes a sheet of random findings
//! per rule to be judged by reading the code, `record` adds the judged rows to
//! `docs/calibration/verdicts.tsv`, and `report` writes `docs/calibration/summary.md` from
//! the findings and the verdicts. `--validate` measures speed, memory, robustness and
//! findings at the default tier on a fixed selection of projects and writes
//! `docs/calibration/validation.md` and `validation.json`. `docs/calibration/README.md` describes the method and the
//! policy that turns the numbers into tiers.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

mod certainty;
mod fetch;
mod paths;
mod review;
mod run;
mod stats;
mod validate;

pub(crate) use paths::is_test;

pub(crate) const CORPUS: &str = "docs/calibration/corpus.tsv";
pub(crate) const VERDICTS: &str = "docs/calibration/verdicts.tsv";
pub(crate) const SUMMARY: &str = "docs/calibration/summary.md";

/// Runs `cargo xtask calibrate <args>`, or returns `None` if the arguments are not valid.
pub(crate) fn run(root: &Path, args: &[String]) -> Option<Vec<String>> {
    let (command, rest) = args.split_first()?;
    let command = if command == "--validate" { "validate" } else { command.as_str() };
    let options = Options::parse(rest)?;
    let corpus = match Corpus::read(root) {
        Ok(corpus) => corpus,
        Err(problem) => return Some(vec![problem]),
    };
    Some(match command {
        "fetch" => fetch::run(&corpus, &options),
        "run" => run::run(root, &corpus, &options),
        "sample" => review::sample(root, &corpus, &options),
        "record" => review::record(root, &corpus, &options),
        "report" => stats::report(root, &corpus, &options),
        "certainty" => certainty::run(root, &options),
        "validate" => validate::run(root, &corpus, &options),
        _ => return None,
    })
}

/// The flags of every subcommand; each uses the ones that concern it.
#[derive(Debug, Default)]
pub(crate) struct Options {
    pub(crate) langs: Vec<String>,
    pub(crate) jobs: Option<usize>,
    pub(crate) budget_gb: Option<u64>,
    pub(crate) binary: Option<PathBuf>,
    pub(crate) cost: bool,
    pub(crate) rules: Vec<String>,
    pub(crate) tier: Option<String>,
    pub(crate) candidates: bool,
    pub(crate) samples: Option<usize>,
    pub(crate) seed: u64,
    pub(crate) out: Option<PathBuf>,
    pub(crate) context: usize,
    pub(crate) check: bool,
    pub(crate) files: Vec<PathBuf>,
    pub(crate) count: Option<usize>,
    pub(crate) timeout: Option<u64>,
}

impl Options {
    fn parse(args: &[String]) -> Option<Self> {
        let mut options = Self { seed: 1, context: 4, ..Self::default() };
        let mut args = args.iter();
        while let Some(arg) = args.next() {
            match arg.as_str() {
                "--lang" => options.langs.push(args.next()?.clone()),
                "--jobs" => options.jobs = Some(args.next()?.parse().ok().filter(|n| *n > 0)?),
                "--budget-gb" => options.budget_gb = Some(args.next()?.parse().ok()?),
                "--binary" => options.binary = Some(PathBuf::from(args.next()?)),
                "--cost" => options.cost = true,
                "--rule" => options.rules.push(args.next()?.clone()),
                "--tier" => options.tier = Some(args.next()?.clone()),
                "--candidates" => options.candidates = true,
                "-n" => options.samples = Some(args.next()?.parse().ok()?),
                "--seed" => options.seed = args.next()?.parse().ok()?,
                "--out" => options.out = Some(PathBuf::from(args.next()?)),
                "--context" => options.context = args.next()?.parse().ok()?,
                "--check" => options.check = true,
                "--count" => options.count = Some(args.next()?.parse().ok().filter(|n| *n > 0)?),
                "--timeout" => options.timeout = Some(args.next()?.parse().ok().filter(|n| *n > 0)?),
                flag if flag.starts_with('-') => return None,
                file => options.files.push(PathBuf::from(file)),
            }
        }
        Some(options)
    }

    fn wants(&self, lang: &str) -> bool {
        self.langs.is_empty() || self.langs.iter().any(|l| l == lang)
    }
}

/// One project of the corpus, as listed in `docs/calibration/corpus.tsv`.
#[derive(Clone, Debug)]
pub(crate) struct Project {
    pub(crate) lang: String,
    /// `owner/name` on GitHub.
    pub(crate) repo: String,
    pub(crate) kind: String,
    /// The commit the tarball is taken at, or `-` for a tree linked from elsewhere.
    pub(crate) commit: String,
    pub(crate) license: String,
    /// Where the tree comes from: `github`, or `bench:<path>` for a tree below
    /// `~/.cache/tx0-bench` that is linked instead of downloaded.
    pub(crate) source: String,
    /// The size of the repository on GitHub in kilobytes, as listed.
    pub(crate) size_kb: u64,
    /// The directory name below `<lang>/`.
    pub(crate) name: String,
}

impl Project {
    /// The short name used in sheets and verdicts: `<lang>/<name>`.
    pub(crate) fn key(&self) -> String {
        format!("{}/{}", self.lang, self.name)
    }
}

#[derive(Debug)]
pub(crate) struct Corpus {
    pub(crate) projects: Vec<Project>,
    /// Where the trees are.
    pub(crate) dir: PathBuf,
}

impl Corpus {
    fn read(root: &Path) -> Result<Self, String> {
        let text = fs::read_to_string(root.join(CORPUS)).map_err(|e| format!("cannot read {CORPUS}: {e}"))?;
        let mut projects: Vec<Project> = Vec::new();
        let mut names: BTreeMap<(String, String), usize> = BTreeMap::new();
        for (number, line) in text.lines().enumerate() {
            if line.starts_with('#') || line.trim().is_empty() {
                continue;
            }
            let fields: Vec<&str> = line.split('\t').collect();
            let [lang, repo, kind, commit, license, _stars, size, source] = fields[..] else {
                return Err(format!("{CORPUS}:{}: expected 8 fields separated by tabs", number + 1));
            };
            let base = repo.rsplit('/').next().unwrap_or(repo).to_owned();
            *names.entry((lang.to_owned(), base.to_lowercase())).or_default() += 1;
            projects.push(Project {
                lang: lang.to_owned(),
                repo: repo.to_owned(),
                kind: kind.to_owned(),
                commit: commit.to_owned(),
                license: license.to_owned(),
                source: source.to_owned(),
                size_kb: size.parse().unwrap_or(0),
                name: base,
            });
        }
        // Two projects of one language with the same name are told apart by their owner.
        for project in &mut projects {
            if names[&(project.lang.clone(), project.name.to_lowercase())] > 1 {
                project.name = project.repo.replace('/', "__");
            }
        }
        let dir =
            std::env::var_os("TX0_CALIB").map_or_else(|| home().join(".cache/tx0-calib"), PathBuf::from);
        Ok(Self { projects, dir })
    }

    pub(crate) fn tree(&self, project: &Project) -> PathBuf {
        self.dir.join(&project.lang).join(&project.name)
    }

    /// Where results, caches and sheets are kept.
    pub(crate) fn work(&self) -> PathBuf {
        self.dir.join(".work")
    }

    /// The projects of the requested languages whose trees are there.
    pub(crate) fn present<'a>(&'a self, options: &'a Options) -> impl Iterator<Item = &'a Project> + 'a {
        self.projects.iter().filter(|p| options.wants(&p.lang) && self.tree(p).join(fetch::MARKER).is_file())
    }
}

pub(crate) fn home() -> PathBuf {
    std::env::var_os("HOME").map_or_else(|| PathBuf::from("."), PathBuf::from)
}
