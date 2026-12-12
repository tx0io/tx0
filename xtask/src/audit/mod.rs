//! `cargo xtask rules-audit`: checks every rule of every pack against what a rule of this
//! project has to have, and fails if one falls short.
//!
//! - **Metadata**: the id, the summary, the tags and the area they give, the tier and the
//!   level, documentation that says what the rule finds and why, and fixes whose safety is
//!   declared and tested. See [`meta`].
//! - **Tests**: an example with a finding and code without one, run through the variants
//!   that keep the meaning of the code; a test of every fix; and fixes that, applied to the
//!   examples, leave code that parses and that the rule no longer reports. See [`dynamic`].
//!   Deep input and random input are tested for all rules at once by the tests of
//!   `crates/cli`, which this audit makes sure exist.
//! - **Organization**: no two rules of a pack for one concept, one name for a concept in
//!   every pack, style and metric rules only in `all` and bugs never there, and rules for
//!   a framework silent in files that do not import it. See [`organize`].
//!
//! What each rule costs is measured by `cargo xtask bench`, which has budgets per rule and
//! per tier. With `--write`, the counts of the audit are written to `docs/rules-audit.md`;
//! without it, the audit also fails if that file is out of date.

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::fs;
use std::path::Path;

use tx0_rule::{LanguagePack, Rule};

mod dynamic;
mod meta;
mod organize;
mod source;

use source::{Call, Definition};

/// The audit report: its counts are kept in this file between the markers.
const REPORT: &str = "docs/rules-audit.md";
const BEGIN: &str = "<!-- counts: written by `cargo xtask rules-audit --write` -->";
const END: &str = "<!-- end of counts -->";

/// The packs whose problems fail the audit. The problems of the other packs are listed,
/// and a pack joins this list once it has none.
const STRICT: &[&str] = &[];

/// What the audit knows about one pack.
pub(crate) struct Spec {
    /// The language part of the ids, such as `go` in `tx0/go:dead-store`.
    pub(crate) key: &'static str,
    pub(crate) title: &'static str,
    /// The crate of the pack, relative to the repository.
    pub(crate) dir: &'static str,
    pub(crate) rules: fn() -> Vec<Box<dyn Rule>>,
    /// The language pack an example helper runs its examples in.
    pub(crate) pack: fn(helper: &str) -> LanguagePack,
    /// Example helpers that also check the variants of the example.
    pub(crate) variant_helpers: &'static [&'static str],
    /// Helpers that apply the fixes of a rule and check the outcome.
    pub(crate) fix_helpers: &'static [&'static str],
    /// How an example marks a line that must have a finding.
    pub(crate) want: &'static str,
    /// What an example helper does to the text before it is checked.
    pub(crate) prepare: fn(&str) -> String,
    /// Whether a line of source imports a module.
    pub(crate) import: fn(&str) -> bool,
}

#[allow(clippy::too_many_lines, reason = "one entry for each pack")]
pub(crate) fn specs() -> Vec<Spec> {
    vec![
        Spec {
            key: "go",
            title: "Go",
            dir: "crates/rules-go",
            rules: tx0_go_rules::rules,
            pack: |_| tx0_go_rules::pack_with(Vec::new()),
            variant_helpers: &[
                "example",
                "example_at",
                "example_max",
                "example_except",
                "example_as",
                "example_before",
            ],
            fix_helpers: &["fixed"],
            want: "// want \"",
            prepare: str::to_owned,
            import: |line| {
                let line = line.trim_start();
                line.starts_with("import ") || line.starts_with('"') && line.trim_end().ends_with('"')
            },
        },
        Spec {
            key: "python",
            title: "Python",
            dir: "crates/rules-python",
            rules: tx0_python_rules::rules,
            pack: |_| tx0_python_rules::pack_with(Vec::new()),
            variant_helpers: &[
                "example",
                "example_at",
                "example_max",
                "example_except",
                "example_as",
                "example_at_start",
                "example_from",
            ],
            fix_helpers: &["fixed", "fixes"],
            want: "# want \"",
            prepare: |text| text.replace("# want \"", "# // want \""),
            import: |line| {
                let line = line.trim_start();
                line.starts_with("import ") || line.starts_with("from ") && line.contains(" import ")
            },
        },
        Spec {
            key: "ts",
            title: "JavaScript and TypeScript",
            dir: "crates/rules-ts",
            rules: tx0_ts_rules::rules,
            pack: |helper| {
                let dialect = if helper.contains("tsx") {
                    tx0_ts::Dialect::TSX
                } else if helper.starts_with("js") {
                    tx0_ts::Dialect::JAVASCRIPT
                } else {
                    tx0_ts::Dialect::TYPESCRIPT
                };
                tx0_ts_rules::pack_with(dialect, Vec::new())
            },
            variant_helpers: &[
                "example",
                "example_tsx",
                "example_in",
                "example_at",
                "example_max",
                "js_example",
                "tsx_example",
                "project_example",
            ],
            fix_helpers: &["fixed", "fixed_in", "fixes_to"],
            want: "// want \"",
            prepare: str::to_owned,
            import: |line| {
                let line = line.trim_start();
                line.starts_with("import ") || line.contains("require(")
            },
        },
        Spec {
            key: "java",
            title: "Java",
            dir: "crates/rules-java",
            rules: tx0_java_rules::rules,
            pack: |_| tx0_java_rules::pack_with(Vec::new()),
            variant_helpers: &[
                "example",
                "example_where_comments_matter",
                "example_with",
                "example_at",
                "example_max",
                "example_except",
                "example_as",
                "project_example",
            ],
            fix_helpers: &["fixed", "fixed_on"],
            want: "// want \"",
            prepare: str::to_owned,
            import: |line| line.trim_start().starts_with("import "),
        },
        Spec {
            key: "c",
            title: "C",
            dir: "crates/rules-c",
            rules: tx0_c_rules::rules,
            pack: |_| tx0_c_rules::pack_with(Vec::new()),
            variant_helpers: &[
                "example",
                "example_at",
                "example_max",
                "example_except",
                "example_as",
                "example_plain",
            ],
            fix_helpers: &["fixed"],
            want: "// want \"",
            prepare: str::to_owned,
            import: |line| line.trim_start().starts_with("#include"),
        },
        Spec {
            key: "kotlin",
            title: "Kotlin",
            dir: "crates/rules-kotlin",
            rules: tx0_kotlin_rules::rules,
            pack: |_| tx0_kotlin_rules::pack_with(Vec::new()),
            variant_helpers: &[
                "example",
                "example_where_comments_matter",
                "example_where_lines_matter",
                "example_at",
                "example_max",
                "example_as",
            ],
            fix_helpers: &["fixed"],
            want: "// want \"",
            prepare: str::to_owned,
            import: |line| line.trim_start().starts_with("import "),
        },
        Spec {
            key: "php",
            title: "PHP",
            dir: "crates/rules-php",
            rules: tx0_php_rules::rules,
            pack: |_| tx0_php_rules::pack_with(Vec::new()),
            variant_helpers: &[
                "example",
                "example_where_comments_matter",
                "example_at",
                "example_max",
                "example_as",
                "example_from",
            ],
            fix_helpers: &["fixed"],
            want: "// want \"",
            prepare: str::to_owned,
            import: |line| {
                let line = line.trim_start();
                line.starts_with("use ") || line.starts_with("require") || line.starts_with("include")
            },
        },
        Spec {
            key: "rust",
            title: "Rust",
            dir: "crates/rules-rust",
            rules: tx0_rust_rules::rules,
            pack: |_| tx0_rust_rules::pack_with(Vec::new()),
            variant_helpers: &[
                "example",
                "example_where_comments_matter",
                "example_where_lines_matter",
                "example_at",
                "example_max",
                "example_as",
                "example_from",
            ],
            fix_helpers: &["fixed"],
            want: "// want \"",
            prepare: str::to_owned,
            import: |line| line.trim_start().starts_with("use "),
        },
        Spec {
            key: "csharp",
            title: "C#",
            dir: "crates/rules-csharp",
            rules: tx0_csharp_rules::rules,
            pack: |_| tx0_csharp_rules::pack_with(Vec::new()),
            variant_helpers: &[
                "example",
                "example_where_comments_matter",
                "example_of_whole_file",
                "example_at",
                "example_max",
                "example_as",
            ],
            fix_helpers: &["fixed"],
            want: "// want \"",
            prepare: str::to_owned,
            import: |line| line.trim_start().starts_with("using "),
        },
        Spec {
            key: "cpp",
            title: "C++",
            dir: "crates/rules-cpp",
            rules: tx0_cpp_rules::rules,
            pack: |_| tx0_cpp_rules::pack_with(Vec::new()),
            variant_helpers: &["example", "example_at", "example_max", "example_as"],
            fix_helpers: &["fixed"],
            want: "// want \"",
            prepare: str::to_owned,
            import: |line| line.trim_start().starts_with("#include"),
        },
        Spec {
            key: "sql",
            title: "SQL",
            dir: "crates/rules-sql",
            rules: tx0_sql_rules::rules,
            pack: |_| tx0_sql_rules::pack_with(None, Vec::new()),
            variant_helpers: &["example", "example_at", "example_max", "example_as"],
            fix_helpers: &["fixed"],
            want: "-- want \"",
            prepare: |text| text.replace("-- want \"", "-- // want \""),
            import: |_| false,
        },
        Spec {
            key: "shell",
            title: "Shell",
            dir: "crates/rules-shell",
            rules: tx0_shell_rules::rules,
            pack: |_| tx0_shell_rules::pack_with(Vec::new()),
            variant_helpers: &["example"],
            fix_helpers: &[],
            want: "# want \"",
            prepare: |text| text.replace("# want \"", "# // want \""),
            import: |_| false,
        },
        Spec {
            key: "secrets",
            title: "Secrets",
            dir: "crates/rules-secrets",
            rules: tx0_secrets_rules::rules,
            pack: |_| tx0_secrets_rules::pack_with(Vec::new()),
            variant_helpers: &[],
            fix_helpers: &[],
            want: "// want \"",
            prepare: str::to_owned,
            import: |_| false,
        },
    ]
}

/// One rule with everything the audit found about it.
pub(crate) struct Audited<'s> {
    pub(crate) spec: &'s Spec,
    pub(crate) rule: Box<dyn Rule>,
    /// The id without `tx0/<pack>:`.
    pub(crate) name: String,
    pub(crate) definition: Option<Definition>,
    pub(crate) examples: Vec<Call>,
    /// Whether a test of the pack names the rule at all.
    pub(crate) mentioned_in_tests: bool,
    /// The applicabilities each fix test of the rule names.
    pub(crate) fix_tests: Vec<Vec<&'static str>>,
}

impl Spec {
    /// Whether the rules of the pack are rows of one table rather than one type each, as
    /// the detectors of secrets are. Their definition and documentation are the table, and
    /// a corpus test runs them all.
    pub(crate) fn is_table_row(&self) -> bool {
        self.key == "secrets"
    }
}

impl Audited<'_> {
    pub(crate) fn id(&self) -> &str {
        &self.rule.info().id
    }

    /// The examples that also check the variants.
    pub(crate) fn variant_examples(&self) -> impl Iterator<Item = &Call> {
        self.examples.iter().filter(|c| self.spec.variant_helpers.contains(&c.helper.as_str()))
    }
}

/// A shortcoming of a rule.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Problem {
    pub(crate) rule: String,
    /// The group of the check, such as `metadata` or `tests`, for the counts.
    pub(crate) group: &'static str,
    pub(crate) message: String,
}

impl Problem {
    pub(crate) fn new(rule: &str, group: &'static str, message: impl Into<String>) -> Self {
        Self { rule: rule.to_owned(), group, message: message.into() }
    }
}

pub(crate) const GROUPS: [&str; 4] = ["metadata", "tests", "organization", "examples"];

/// Collects every rule of every pack with its definition, examples and fix tests.
pub(crate) fn collect<'s>(root: &Path, specs: &'s [Spec]) -> Vec<Audited<'s>> {
    let mut out = Vec::new();
    for spec in specs {
        let rules = (spec.rules)();
        let prefix = format!("tx0/{}:", spec.key);
        let names: Vec<String> = rules
            .iter()
            .map(|r| r.info().id.strip_prefix(&prefix).unwrap_or(&r.info().id).to_owned())
            .collect();
        let definitions = source::definitions(root, &root.join(spec.dir).join("src"), &names);
        let mut helpers: Vec<&str> = spec.variant_helpers.to_vec();
        helpers.extend(["check_example", "check_example_in", "project_example"]);
        let mut calls: BTreeMap<String, Vec<Call>> = BTreeMap::new();
        for (name, call) in source::example_calls(root, &root.join(spec.dir).join("tests"), &helpers) {
            calls.entry(name).or_default().push(call);
        }
        let mut fixes: BTreeMap<String, Vec<Vec<&'static str>>> = BTreeMap::new();
        for (name, named) in source::fix_calls(&root.join(spec.dir).join("tests"), spec.fix_helpers) {
            fixes.entry(name).or_default().push(named);
        }
        let tests: String = source::rust_files(&root.join(spec.dir).join("tests"))
            .iter()
            .filter_map(|f| fs::read_to_string(f).ok())
            .collect();
        for ((rule, name), definition) in rules.into_iter().zip(names).zip(definitions) {
            out.push(Audited {
                spec,
                mentioned_in_tests: tests.contains(&format!("\"{name}\""))
                    || tests.contains(&format!(":{name}\"")),
                examples: calls.remove(&name).unwrap_or_default(),
                fix_tests: fixes.remove(&name).unwrap_or_default(),
                rule,
                name,
                definition,
            });
        }
    }
    out
}

pub(crate) fn run(root: &Path, write: bool) -> Vec<String> {
    let specs = specs();
    let rules = collect(root, &specs);
    let mut problems = Vec::new();
    for rule in &rules {
        problems.extend(meta::check(rule));
    }
    problems.extend(organize::check(&rules));
    problems.extend(dynamic::check(&rules));
    problems.extend(generic_tests(root, &specs));
    problems.sort();
    problems.dedup();
    let counts = counts(&specs, &rules, &problems);
    print!("{counts}");
    // The packs that are not strict yet have their problems listed without failing.
    let strict = |p: &&Problem| {
        let pack = p.rule.strip_prefix("tx0/").unwrap_or(&p.rule);
        STRICT.contains(&pack.split(':').next().unwrap_or(pack)) || !p.rule.starts_with("tx0/")
    };
    for problem in problems.iter().filter(|p| !strict(p)) {
        println!("report only: {}: {}: {}", problem.rule, problem.group, problem.message);
    }
    let mut out: Vec<String> =
        problems.iter().filter(strict).map(|p| format!("{}: {}: {}", p.rule, p.group, p.message)).collect();
    let path = root.join(REPORT);
    let current = fs::read_to_string(&path).unwrap_or_default();
    let updated = with_counts(&current, &counts);
    if write {
        if let Err(error) = fs::write(&path, &updated) {
            out.push(format!("cannot write {REPORT}: {error}"));
        }
    } else if updated != current {
        out.push(format!("the counts in {REPORT} are out of date; run `cargo xtask rules-audit --write`"));
    }
    out
}

/// The tests that cover every rule of a pack at once: long chains and deep nesting on a
/// small stack in linear time, and random and damaged input without a panic.
fn generic_tests(root: &Path, specs: &[Spec]) -> Vec<Problem> {
    let mut out = Vec::new();
    for (file, what) in [
        ("crates/cli/tests/deep_input.rs", "deep input"),
        ("crates/cli/tests/rules_on_damaged_input.rs", "damaged input"),
    ] {
        let text = fs::read_to_string(root.join(file)).unwrap_or_default();
        for spec in specs {
            let pack = format!("tx0_{}_rules::", spec.key);
            if !text.contains(&pack) {
                out.push(Problem::new(
                    &format!("tx0/{}", spec.key),
                    "tests",
                    format!("{file} does not run the pack on {what}"),
                ));
            }
        }
    }
    out
}

/// The table of rules and problems per pack, in Markdown.
fn counts(specs: &[Spec], rules: &[Audited<'_>], problems: &[Problem]) -> String {
    let mut out = String::from(
        "| Pack | Rules | Areas (sec / rel / maint / perf) | Tiers (def / rec / strict / all) | With fixes |",
    );
    for group in GROUPS {
        let _ = write!(out, " {group} |");
    }
    out.push_str("\n|---|---:|---|---|---:|");
    out.push_str(&"---:|".repeat(GROUPS.len()));
    out.push('\n');
    for spec in specs {
        let mine: Vec<&Audited<'_>> = rules.iter().filter(|r| r.spec.key == spec.key).collect();
        let areas: Vec<String> = tx0_config::Area::ALL
            .iter()
            .map(|a| mine.iter().filter(|r| r.rule.info().area() == *a).count().to_string())
            .collect();
        let tiers: Vec<String> = tx0_config::Tier::ALL
            .iter()
            .map(|t| mine.iter().filter(|r| r.rule.info().tier == *t).count().to_string())
            .collect();
        let fixing = mine.iter().filter(|r| r.definition.as_ref().is_some_and(|d| d.fixes)).count();
        let _ = write!(
            out,
            "| {} | {} | {} | {} | {fixing} |",
            spec.title,
            mine.len(),
            areas.join(" / "),
            tiers.join(" / ")
        );
        let prefix = format!("tx0/{}", spec.key);
        for group in GROUPS {
            let n = problems
                .iter()
                .filter(|p| {
                    p.group == group && (p.rule == prefix || p.rule.starts_with(&format!("{prefix}:")))
                })
                .count();
            let _ = write!(out, " {n} |");
        }
        out.push('\n');
    }
    out
}

/// `text` with the part between the markers replaced by `counts`, or with the markers and
/// the counts appended if it has none.
fn with_counts(text: &str, counts: &str) -> String {
    let block = format!("{BEGIN}\n\n{counts}\n{END}");
    match (text.find(BEGIN), text.find(END)) {
        (Some(start), Some(end)) if start < end => {
            format!("{}{block}{}", &text[..start], &text[end + END.len()..])
        }
        _ => {
            format!("{}{}{block}\n", text, if text.is_empty() || text.ends_with("\n\n") { "" } else { "\n" })
        }
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::{BEGIN, END, with_counts};

    #[test]
    fn counts_are_kept_between_markers() {
        let first = with_counts("# Audit\n\nText.\n", "| a |\n");
        assert!(first.starts_with("# Audit\n\nText.\n\n"));
        assert!(first.contains(&format!("{BEGIN}\n\n| a |\n\n{END}")));
        let second = with_counts(&format!("{first}\nMore.\n"), "| b |\n");
        assert!(second.contains("| b |") && !second.contains("| a |") && second.ends_with("\nMore.\n"));
    }

    #[test]
    fn this_workspace_passes_the_audit() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
        let problems = super::run(root, false);
        assert!(problems.is_empty(), "{}", problems.join("\n"));
    }
}
