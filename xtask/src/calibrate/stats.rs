//! The numbers per rule, the verdicts, and the tier the policy gives each rule.

// Counts become floating point only for shares and rates.
#![allow(clippy::cast_precision_loss)]

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::fs;
use std::path::Path;

use tx0_config::{RuleInfo, Tier};

use super::run::{packs, results, rule_namespace};
use super::{Corpus, Options, Project, SUMMARY, VERDICTS, is_test};

/// One finding of a check of the corpus.
#[derive(Clone, Debug)]
pub(crate) struct Finding {
    pub(crate) rule: String,
    pub(crate) project: usize,
    pub(crate) path: String,
    pub(crate) line: u64,
    pub(crate) message: String,
    pub(crate) identity: String,
    /// The applicability of the fix, if the finding has one.
    pub(crate) fix: Option<String>,
}

impl Finding {
    pub(crate) fn test(&self) -> bool {
        is_test(&self.path)
    }
}

/// How a finding was judged after reading the code.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Verdict {
    /// The code has the defect the rule describes.
    True,
    /// The rule misread the code.
    False,
    /// The code does what the rule describes, on purpose: the finding is right but of no
    /// use to the project.
    Intended,
}

impl Verdict {
    pub(crate) fn parse(text: &str) -> Option<Self> {
        match text.trim() {
            "true" | "t" => Some(Self::True),
            "false" | "f" => Some(Self::False),
            "intended" | "i" => Some(Self::Intended),
            _ => None,
        }
    }

    pub(crate) const fn as_str(self) -> &'static str {
        match self {
            Self::True => "true",
            Self::False => "false",
            Self::Intended => "intended",
        }
    }
}

/// A stored verdict: `docs/calibration/verdicts.tsv` has one per line, as
/// `rule  verdict  project  path  line  identity  note`.
#[derive(Clone, Debug)]
pub(crate) struct Stored {
    pub(crate) rule: String,
    pub(crate) verdict: Verdict,
    pub(crate) project: String,
    pub(crate) path: String,
    pub(crate) line: u64,
    pub(crate) identity: String,
    pub(crate) note: String,
}

impl Stored {
    pub(crate) fn key(&self) -> (String, String, String) {
        (self.rule.clone(), self.project.clone(), self.identity.clone())
    }

    pub(crate) fn line(&self) -> String {
        format!(
            "{}\t{}\t{}\t{}\t{}\t{}\t{}",
            self.rule,
            self.verdict.as_str(),
            self.project,
            self.path,
            self.line,
            self.identity,
            self.note
        )
    }
}

pub(crate) const VERDICTS_HEADER: &str = "# rule\tverdict\tproject\tpath\tline\tidentity\tnote\n";

pub(crate) fn read_verdicts(root: &Path) -> Vec<Stored> {
    let text = fs::read_to_string(root.join(VERDICTS)).unwrap_or_default();
    text.lines()
        .filter(|l| !l.starts_with('#') && !l.trim().is_empty())
        .filter_map(|l| {
            let f: Vec<&str> = l.splitn(7, '\t').collect();
            Some(Stored {
                rule: (*f.first()?).to_owned(),
                verdict: Verdict::parse(f.get(1)?)?,
                project: (*f.get(2)?).to_owned(),
                path: (*f.get(3)?).to_owned(),
                line: f.get(4)?.parse().ok()?,
                identity: (*f.get(5)?).to_owned(),
                note: f.get(6).map_or_else(String::new, |s| (*s).to_owned()),
            })
        })
        .collect()
}

/// The findings of `tx0 check --format json` as compact lines of
/// `rule  path  line  identity  fix  message`, with `-` for no fix: the JSON holds much
/// that calibration does not need.
pub(crate) fn compact(json: &str) -> String {
    let mut out = String::new();
    for line in json.lines() {
        let Ok(value) = tx0_json::parse(line) else { continue };
        let text = |key: &str| {
            value.get(key).and_then(|v| v.as_str()).unwrap_or_default().replace(['\t', '\n', '\r'], " ")
        };
        let start_line = value
            .get("range")
            .and_then(|r| r.get("start_line"))
            .and_then(tx0_json::Value::as_u64)
            .unwrap_or(0);
        let fix = value
            .get("fix")
            .filter(|f| !f.is_null())
            .map_or("-", |f| f.get("applicability").and_then(|a| a.as_str()).unwrap_or("unknown"));
        let _ = writeln!(
            out,
            "{}\t{}\t{start_line}\t{}\t{fix}\t{}",
            text("rule"),
            text("path"),
            text("identity"),
            text("message")
        );
    }
    out
}

/// The findings of every project whose results are there.
pub(crate) fn findings(corpus: &Corpus, projects: &[&Project]) -> Vec<Finding> {
    let mut out = Vec::new();
    for (index, project) in projects.iter().enumerate() {
        let Ok(text) = fs::read_to_string(results(corpus, project).with_extension("tsv")) else { continue };
        for line in text.lines() {
            let mut f = line.splitn(6, '\t');
            let (Some(rule), Some(path), Some(at), Some(identity), Some(fix), Some(message)) =
                (f.next(), f.next(), f.next(), f.next(), f.next(), f.next())
            else {
                continue;
            };
            out.push(Finding {
                rule: rule.to_owned(),
                project: index,
                path: path.to_owned(),
                line: at.parse().unwrap_or(0),
                message: message.to_owned(),
                identity: identity.to_owned(),
                fix: (fix != "-").then(|| fix.to_owned()),
            });
        }
    }
    out
}

/// Lines of code per namespace, apart for code and tests, over the projects.
fn lines(corpus: &Corpus, projects: &[&Project]) -> BTreeMap<String, (u64, u64)> {
    let mut out: BTreeMap<String, (u64, u64)> = BTreeMap::new();
    for project in projects {
        let text = fs::read_to_string(results(corpus, project).with_extension("lines")).unwrap_or_default();
        for line in text.lines() {
            let f: Vec<&str> = line.split('\t').collect();
            let [ns, kind, _files, lines] = f[..] else { continue };
            let entry = out.entry(ns.to_owned()).or_default();
            let lines: u64 = lines.parse().unwrap_or(0);
            if kind == "test" {
                entry.1 += lines;
            } else {
                entry.0 += lines;
            }
        }
    }
    out
}

/// What the corpus says about one rule.
#[derive(Clone, Debug, Default)]
pub(crate) struct RuleStats {
    pub(crate) code: usize,
    pub(crate) tests: usize,
    pub(crate) projects: usize,
    /// The largest share of the findings outside tests that one project has.
    pub(crate) max_share: f64,
    pub(crate) per_kloc: f64,
    /// The share of findings that come with a fix.
    pub(crate) fixed: f64,
    /// The share of its language's analysis time the rule takes.
    pub(crate) cpu: Option<f64>,
    pub(crate) judged_true: usize,
    pub(crate) judged_false: usize,
    pub(crate) judged_intended: usize,
}

impl RuleStats {
    pub(crate) fn judged(&self) -> usize {
        self.judged_true + self.judged_false + self.judged_intended
    }

    /// The share of judged findings that are true.
    pub(crate) fn precision(&self) -> Option<f64> {
        (self.judged() > 0).then(|| self.judged_true as f64 / self.judged() as f64)
    }

    /// The lower bound of the one-sided 95 % Wilson score interval of the precision.
    pub(crate) fn lower_bound(&self) -> Option<f64> {
        let n = self.judged() as f64;
        let p = self.precision()?;
        let z = 1.645_f64;
        let centre = p + z * z / (2.0 * n);
        let spread = z * (p * (1.0 - p) / n + z * z / (4.0 * n * n)).sqrt();
        Some((centre - spread) / (1.0 + z * z / n))
    }

    /// Whether every finding outside tests was judged, so that the precision on the corpus
    /// is known rather than estimated.
    pub(crate) fn census(&self) -> bool {
        self.code > 0 && self.judged() >= self.code
    }

    /// Whether one project has most of the findings.
    pub(crate) fn dominated(&self) -> bool {
        self.code >= 5 && (self.projects == 1 || self.max_share > 0.6)
    }
}

/// What a rule finds, by its tags: defects (bugs, security problems, clear misuse), smells,
/// or style, metrics and opinion.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Kind {
    Defect,
    Smell,
    Style,
}

pub(crate) fn kind(info: &RuleInfo) -> Kind {
    let has = |tag: &str| info.tags.iter().any(|t| t == tag);
    if has("style") || (!info.params.is_empty() && has("maintainability")) {
        Kind::Style
    } else if has("bug") || has("security") {
        Kind::Defect
    } else {
        Kind::Smell
    }
}

/// The findings outside test code above which a rule is left out of the tiers on its
/// corpus: whatever its precision, that many findings are noise and cost time.
const VOLUME: usize = 20_000;

/// The tier the policy of `docs/calibration/README.md` gives a rule, with the reason.
pub(crate) fn propose(info: &RuleInfo, stats: &RuleStats) -> (Tier, &'static str) {
    let current = info.tier;
    if current == Tier::All {
        return (current, "outside the tiers");
    }
    if stats.code > VOLUME {
        return (Tier::All, "too many findings for a tier");
    }
    let kind = kind(info);
    if kind == Kind::Style {
        return (Tier::Strict, "style, metric or opinion");
    }
    let needed = stats.code.min(20);
    if stats.code == 0 {
        let tier = if kind == Kind::Smell { current.max(Tier::Recommended) } else { current };
        return (tier, "no findings outside tests");
    }
    if stats.judged() < needed {
        let tier = if kind == Kind::Smell { current.max(Tier::Recommended) } else { current };
        return (tier, "not judged enough");
    }
    let precision = stats.precision().unwrap_or(0.0);
    let bound = stats.lower_bound().unwrap_or(0.0);
    let clean_census = stats.census() && stats.judged_false + stats.judged_intended == 0;
    if kind == Kind::Defect && (bound >= 0.90 || clean_census) {
        if stats.dominated() {
            return (Tier::Recommended, "precise, but one project has most findings");
        }
        return (Tier::Default, "precise defect");
    }
    if precision >= 0.75 {
        return (
            Tier::Recommended,
            if kind == Kind::Smell { "smell" } else { "precision below the default bound" },
        );
    }
    (Tier::Strict, "precision below 75 %")
}

/// The catalog of every rule of the packs.
pub(crate) fn catalog() -> Vec<RuleInfo> {
    let mut infos: Vec<RuleInfo> =
        packs().iter().flat_map(|p| p.rules.iter().map(|r| r.info().clone())).collect::<Vec<_>>();
    infos.sort_by(|a, b| a.id.cmp(&b.id));
    infos.dedup_by(|a, b| a.id == b.id);
    infos
}

/// The statistics of every rule, with the verdicts that match a current finding.
pub(crate) fn compute(
    root: &Path,
    corpus: &Corpus,
    projects: &[&Project],
    findings: &[Finding],
) -> BTreeMap<String, RuleStats> {
    let lines = lines(corpus, projects);
    let costs = costs(corpus);
    let mut by_rule: BTreeMap<String, Vec<&Finding>> = BTreeMap::new();
    for finding in findings {
        by_rule.entry(finding.rule.clone()).or_default().push(finding);
    }
    let mut out: BTreeMap<String, RuleStats> = BTreeMap::new();
    for info in catalog() {
        let mut stats = RuleStats::default();
        let all = by_rule.get(&info.id).map_or(&[][..], Vec::as_slice);
        let code: Vec<&&Finding> = all.iter().filter(|f| !f.test()).collect();
        stats.code = code.len();
        stats.tests = all.len() - code.len();
        let mut per_project: BTreeMap<usize, usize> = BTreeMap::new();
        for f in &code {
            *per_project.entry(f.project).or_default() += 1;
        }
        stats.projects = per_project.len();
        stats.max_share = per_project.values().max().map_or(0.0, |&m| m as f64 / stats.code.max(1) as f64);
        let ns = rule_namespace(&info.id);
        let kloc = lines.get(&ns).map_or(0.0, |(code, _)| *code as f64 / 1000.0);
        stats.per_kloc = if kloc > 0.0 { stats.code as f64 / kloc } else { 0.0 };
        stats.fixed = if all.is_empty() {
            0.0
        } else {
            all.iter().filter(|f| f.fix.is_some()).count() as f64 / all.len() as f64
        };
        stats.cpu = costs.get(&(ns.clone(), info.id.clone())).and_then(|nanos| {
            let total = costs.get(&(ns.clone(), "#analysis".to_owned()))?;
            (*total > 0).then(|| *nanos as f64 / *total as f64)
        });
        out.insert(info.id.clone(), stats);
    }
    // A verdict counts once for every finding outside test code that it judges: findings
    // with the same identity in one project, as in copies of a file, share a verdict.
    let verdicts: BTreeMap<(String, String, String), Verdict> =
        read_verdicts(root).into_iter().map(|stored| (stored.key(), stored.verdict)).collect();
    for finding in findings.iter().filter(|f| !f.test()) {
        let key = (finding.rule.clone(), projects[finding.project].key(), finding.identity.clone());
        let (Some(verdict), Some(stats)) = (verdicts.get(&key), out.get_mut(&finding.rule)) else { continue };
        match verdict {
            Verdict::True => stats.judged_true += 1,
            Verdict::False => stats.judged_false += 1,
            Verdict::Intended => stats.judged_intended += 1,
        }
    }
    out
}

fn costs(corpus: &Corpus) -> BTreeMap<(String, String), u64> {
    let text = fs::read_to_string(corpus.work().join("cost.tsv")).unwrap_or_default();
    text.lines()
        .filter_map(|l| {
            let f: Vec<&str> = l.split('\t').collect();
            Some(((f.first()?.to_string(), f.get(1)?.to_string()), f.get(2)?.parse().ok()?))
        })
        .collect()
}

/// Writes `docs/calibration/summary.md`, or with `--check` says whether it is current.
pub(crate) fn report(root: &Path, corpus: &Corpus, options: &Options) -> Vec<String> {
    let projects: Vec<&Project> = corpus.present(options).collect();
    if projects.is_empty() {
        return vec![format!(
            "no projects under {}; run `cargo xtask calibrate fetch`",
            corpus.dir.display()
        )];
    }
    let findings = findings(corpus, &projects);
    let stats = compute(root, corpus, &projects, &findings);
    let text = render(corpus, &projects, &stats, &lines(corpus, &projects));
    let path = root.join(SUMMARY);
    if options.check {
        return match fs::read_to_string(&path) {
            Ok(current) if current == text => Vec::new(),
            _ => vec![format!("{SUMMARY} is out of date; run `cargo xtask calibrate report`")],
        };
    }
    fs::write(&path, text).map_or_else(|e| vec![format!("cannot write {SUMMARY}: {e}")], |()| Vec::new())
}

fn percent(share: f64) -> String {
    format!("{:.0} %", share * 100.0)
}

fn render(
    corpus: &Corpus,
    projects: &[&Project],
    stats: &BTreeMap<String, RuleStats>,
    lines: &BTreeMap<String, (u64, u64)>,
) -> String {
    let mut out = String::from(
        "# Calibration summary\n\nThis file is generated by `cargo xtask calibrate report` from the findings of a\n\
         release build at tier `all` on the corpus and from the verdicts in `verdicts.tsv`.\n\
         `README.md` explains the columns and the policy behind the proposed tier.\n\n",
    );
    let mut langs: BTreeMap<&str, usize> = BTreeMap::new();
    for project in projects {
        *langs.entry(project.lang.as_str()).or_default() += 1;
    }
    let _ = writeln!(out, "{} projects of {} listed:", projects.len(), corpus.projects.len());
    for (lang, count) in &langs {
        let _ = write!(out, " {lang} {count},");
    }
    out.pop();
    out.push_str(".\n\n| Rules | Lines of code | Lines of tests |\n|---|---:|---:|\n");
    for (ns, (code, tests)) in lines {
        let _ = writeln!(out, "| {ns} | {code} | {tests} |");
    }
    let infos = catalog();
    let mut by_ns: BTreeMap<String, Vec<&RuleInfo>> = BTreeMap::new();
    for info in &infos {
        by_ns.entry(rule_namespace(&info.id)).or_default().push(info);
    }
    for (ns, rules) in by_ns {
        let _ = write!(
            out,
            "\n## {ns}\n\n| Rule | Tier | Proposed | Code | Tests | Projects | Top share | Per KLOC | Fix | CPU | \
             Judged | True | False | Intended | Precision | Lower bound | Why |\n\
             |---|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---|\n"
        );
        let mut rules = rules.clone();
        rules.sort_by(|a, b| (a.tier, &a.id).cmp(&(b.tier, &b.id)));
        for info in rules {
            let s = &stats[&info.id];
            let (proposed, why) = propose(info, s);
            let name = info.id.split_once(':').map_or(info.id.as_str(), |(_, n)| n);
            let _ = writeln!(
                out,
                "| `{name}` | {} | {} | {} | {} | {} | {} | {:.3} | {} | {} | {} | {} | {} | {} | {} | {} | {} |",
                info.tier,
                if proposed == info.tier { String::new() } else { proposed.to_string() },
                s.code,
                s.tests,
                s.projects,
                if s.code == 0 { String::new() } else { percent(s.max_share) },
                s.per_kloc,
                if s.code + s.tests == 0 { String::new() } else { percent(s.fixed) },
                s.cpu.map_or_else(String::new, |c| format!("{:.1} %", c * 100.0)),
                s.judged(),
                s.judged_true,
                s.judged_false,
                s.judged_intended,
                s.precision().map_or_else(String::new, percent),
                s.lower_bound().map_or_else(String::new, percent),
                if proposed == info.tier { "" } else { why },
            );
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::RuleStats;

    fn judged(t: usize, f: usize, i: usize) -> RuleStats {
        RuleStats { judged_true: t, judged_false: f, judged_intended: i, ..RuleStats::default() }
    }

    #[test]
    fn the_lower_bound_needs_25_clean_verdicts_to_reach_90_percent() {
        let bound = |s: RuleStats| s.lower_bound().expect("judged");
        assert!(bound(judged(20, 0, 0)) < 0.90);
        assert!(bound(judged(25, 0, 0)) >= 0.90);
        assert!(bound(judged(24, 1, 0)) < 0.90);
        assert!((bound(judged(50, 50, 0)) - 0.418).abs() < 0.01);
        assert_eq!(judged(0, 0, 0).lower_bound(), None);
    }
}
