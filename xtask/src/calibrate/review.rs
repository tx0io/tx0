//! Judging findings: a sheet of random findings per rule, and the verdicts kept from it.
//!
//! A sheet is a TSV file with an empty `verdict` column, to be filled with `true`, `false`
//! or `intended` after reading the code, and a text file next to it with the lines around
//! each finding. `record` adds the filled rows to `docs/calibration/verdicts.tsv`. A
//! verdict belongs to a finding by rule, project and the finding's identity, which stays
//! the same when unrelated code changes, so verdicts carry over to later runs; a verdict
//! whose finding is no longer reported no longer counts.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::fs;
use std::path::Path;

use tx0_config::Tier;

use super::stats::{Kind, Stored, VERDICTS_HEADER, Verdict, catalog, findings, kind, read_verdicts};
use super::{Corpus, Options, Project, VERDICTS};

/// A small generator of random numbers, so that a seed gives the same sheet everywhere.
struct SplitMix(u64);

impl SplitMix {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    fn shuffle<T>(&mut self, items: &mut [T]) {
        for i in (1..items.len()).rev() {
            let j = usize::try_from(self.next() % (i as u64 + 1)).unwrap_or(0);
            items.swap(i, j);
        }
    }
}

/// The rules to sample: those named, or those up to a tier, and with `--candidates` also
/// the recommended rules that find defects.
fn chosen(options: &Options) -> Result<BTreeSet<String>, String> {
    if !options.rules.is_empty() {
        return Ok(options.rules.iter().cloned().collect());
    }
    let tier = match options.tier.as_deref() {
        None => Tier::Default,
        Some(text) => Tier::parse(text).ok_or_else(|| format!("unknown tier `{text}`"))?,
    };
    Ok(catalog()
        .into_iter()
        .filter(|info| {
            options.langs.is_empty()
                || options.langs.iter().any(|l| super::run::rule_namespace(&info.id) == *l)
        })
        .filter(|info| {
            info.tier <= tier
                || (options.candidates && info.tier == Tier::Recommended && kind(info) == Kind::Defect)
        })
        .map(|info| info.id)
        .collect())
}

pub(crate) fn sample(root: &Path, corpus: &Corpus, options: &Options) -> Vec<String> {
    let rules = match chosen(options) {
        Ok(rules) => rules,
        Err(problem) => return vec![problem],
    };
    // Rules are chosen by their namespace with `--lang`; the projects are all of them.
    let everything = Options { langs: Vec::new(), ..Options::default() };
    let projects: Vec<&Project> = corpus.present(&everything).collect();
    let findings = findings(corpus, &projects);
    let judged: BTreeSet<(String, String, String)> = read_verdicts(root).iter().map(Stored::key).collect();
    let wanted = options.samples.unwrap_or(25);
    let mut rng = SplitMix(options.seed);
    let mut by_rule: BTreeMap<&str, Vec<&super::stats::Finding>> = BTreeMap::new();
    for finding in &findings {
        if rules.contains(&finding.rule) && !finding.test() {
            by_rule.entry(&finding.rule).or_default().push(finding);
        }
    }
    let mut sheet =
        String::from("# n\tverdict\tnote\trule\tproject\tpath\tline\tidentity\tmessage\texcerpt\n");
    let mut context = String::new();
    let mut n = 0;
    for (rule, all) in by_rule {
        let key = |f: &super::stats::Finding| (f.rule.clone(), projects[f.project].key(), f.identity.clone());
        let done = all.iter().filter(|f| judged.contains(&key(f))).count();
        let mut open: BTreeMap<usize, Vec<&super::stats::Finding>> = BTreeMap::new();
        for f in all.iter().filter(|f| !judged.contains(&key(f))) {
            open.entry(f.project).or_default().push(f);
        }
        // One finding per project in turn, so that a project with many findings does not
        // fill the sample.
        let mut queues: Vec<Vec<&super::stats::Finding>> = open.into_values().collect();
        rng.shuffle(&mut queues);
        for queue in &mut queues {
            rng.shuffle(queue);
        }
        let mut picked = Vec::new();
        while picked.len() + done < wanted && queues.iter().any(|q| !q.is_empty()) {
            for queue in &mut queues {
                if picked.len() + done >= wanted {
                    break;
                }
                if let Some(f) = queue.pop() {
                    picked.push(f);
                }
            }
        }
        for f in picked {
            n += 1;
            let project = projects[f.project];
            let text = fs::read_to_string(corpus.tree(project).join(&f.path)).unwrap_or_default();
            let lines: Vec<&str> = text.lines().collect();
            let line = usize::try_from(f.line).unwrap_or(0);
            let excerpt = lines.get(line.saturating_sub(1)).map_or("", |l| l.trim());
            let _ = writeln!(
                sheet,
                "{n}\t\t\t{rule}\t{}\t{}\t{}\t{}\t{}\t{}",
                project.key(),
                f.path,
                f.line,
                f.identity,
                clean(&f.message),
                clean(&excerpt.chars().take(200).collect::<String>())
            );
            let _ = writeln!(context, "## {n} {rule} {} {}:{}\n{}", project.key(), f.path, f.line, f.message);
            let first = line.saturating_sub(options.context + 1);
            for (i, text) in lines.iter().enumerate().skip(first).take(options.context * 2 + 1) {
                let marker = if i + 1 == line { '>' } else { ' ' };
                let _ = writeln!(context, "{marker}{:>6} {text}", i + 1);
            }
            context.push('\n');
        }
    }
    let out = options.out.clone().unwrap_or_else(|| corpus.work().join("sheet.tsv"));
    let written = fs::create_dir_all(out.parent().unwrap_or(Path::new(".")))
        .and_then(|()| fs::write(&out, sheet))
        .and_then(|()| fs::write(out.with_extension("txt"), context));
    match written {
        Ok(()) => {
            println!("{n} findings in {} and {}", out.display(), out.with_extension("txt").display());
            Vec::new()
        }
        Err(error) => vec![format!("cannot write {}: {error}", out.display())],
    }
}

/// Tabs and line breaks would break the sheet.
fn clean(text: &str) -> String {
    text.replace(['\t', '\n', '\r'], " ")
}

pub(crate) fn record(root: &Path, _corpus: &Corpus, options: &Options) -> Vec<String> {
    if options.files.is_empty() {
        return vec!["name the sheets to record".into()];
    }
    let mut stored = read_verdicts(root);
    let mut known: BTreeSet<(String, String, String)> = stored.iter().map(Stored::key).collect();
    let mut problems = Vec::new();
    let mut added = 0;
    for file in &options.files {
        let Ok(text) = fs::read_to_string(file) else {
            problems.push(format!("cannot read {}", file.display()));
            continue;
        };
        for (number, line) in text.lines().enumerate() {
            if line.starts_with('#') || line.trim().is_empty() {
                continue;
            }
            let f: Vec<&str> = line.split('\t').collect();
            let [_, verdict, note, rule, project, path, at, identity, ..] = f[..] else {
                problems.push(format!("{}:{}: not a row of a sheet", file.display(), number + 1));
                continue;
            };
            if verdict.trim().is_empty() {
                continue;
            }
            let Some(verdict) = Verdict::parse(verdict) else {
                problems.push(format!(
                    "{}:{}: verdict `{verdict}` is not true, false or intended",
                    file.display(),
                    number + 1
                ));
                continue;
            };
            let entry = Stored {
                rule: rule.to_owned(),
                verdict,
                project: project.to_owned(),
                path: path.to_owned(),
                line: at.parse().unwrap_or(0),
                identity: identity.to_owned(),
                note: note.trim().to_owned(),
            };
            if known.insert(entry.key()) {
                stored.push(entry);
                added += 1;
            }
        }
    }
    stored
        .sort_by(|a, b| (&a.rule, &a.project, &a.path, a.line).cmp(&(&b.rule, &b.project, &b.path, b.line)));
    let mut out = String::from(VERDICTS_HEADER);
    for entry in &stored {
        out.push_str(&entry.line());
        out.push('\n');
    }
    if let Err(error) = fs::write(root.join(VERDICTS), out) {
        problems.push(format!("cannot write {VERDICTS}: {error}"));
    }
    println!("{added} verdicts added, {} in all", stored.len());
    problems
}
