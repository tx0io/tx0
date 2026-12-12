//! The binary in the loop of a coding agent: the agent format, scoping, comparisons,
//! the gate, fixes and suppressions by id, rule cards and hooks.

mod common;

use common::{Project, Run, array_at, have_git, json, str_at, u64_at};
use tx0_testkit::{Rng, for_each_seed, snapshot};

const GO_BAD: &str = "package main\n\nfunc main() {\n\tx := 1\n\tx = x\n\t_ = x\n}\n";
const GO_GOOD: &str = "package main\n\nfunc main() {}\n";
const PY_BAD: &str = "def f(x):\n    return x or x\n";
const GO_STRICT: &str = "package p\n\nfunc f(x int, ok bool) int {\n\tswitch x {\n\tcase 1:\n\t\tx++\n\t\tbreak\n\t}\n\tif ok == true {\n\t\treturn 1\n\t}\n\treturn x\n}\n";

/// The ids in agent output, in order.
fn ids(agent: &str) -> Vec<String> {
    agent
        .lines()
        .filter_map(|line| {
            let mut words = line.strip_prefix("  ")?.split(' ');
            let first = words.next()?;
            let id = if first == "new" { words.next()? } else { first };
            tx0_diagnostics::is_well_formed(id).then(|| id.to_owned())
        })
        .collect()
}

fn committed(project: &Project) {
    project.git(&["init", "-q"]);
    project.git(&["config", "user.name", "Test"]);
    project.git(&["config", "user.email", "test@example.com"]);
    project.git(&["add", "."]);
    project.git(&["commit", "-q", "-m", "first"]);
}

#[test]
fn the_agent_format_is_compact_and_stable() {
    let project = Project::new();
    project.write("tx0.toml", common::ALL_TIER);
    project.write("src/main.go", GO_BAD);
    project.write("src/p.go", GO_STRICT);
    project.write("lib/a.py", PY_BAD);
    let run = project.tx0(&["check", "--format", "agent"]);
    assert_eq!(run.code, Some(1), "{run:?}");
    assert!(run.stderr.is_empty(), "{}", run.stderr);
    snapshot("agent-check", &run.stdout);
    let again = project.tx0(&["check", "--format", "agent"]);
    assert_eq!(again.stdout, run.stdout, "a cached run gives the same bytes");

    let json = project.tx0(&["check", "--format", "json"]);
    let json_ids: Vec<String> =
        json.stdout.lines().map(|l| str_at(&common::json(l), "id").to_owned()).collect();
    assert_eq!(json_ids, ids(&run.stdout), "every format names findings by the same ids");
    let human = project.tx0(&["check"]);
    for id in &json_ids {
        assert!(human.stdout.contains(&format!("  {id}\n")), "{}", human.stdout);
    }
    let sarif = common::json(&project.tx0(&["check", "--format", "sarif"]).stdout);
    let results = array_at(&sarif, "runs.0.results");
    let sarif_ids: Vec<&str> = results.iter().map(|r| str_at(r, "properties.id")).collect();
    assert_eq!(sarif_ids, json_ids);
    let rules = array_at(&sarif, "runs.0.tool.driver.rules");
    assert!(rules.iter().all(|r| !str_at(r, "shortDescription.text").is_empty()));
    for result in results {
        let index = usize::try_from(common::u64_at(result, "ruleIndex")).unwrap();
        assert_eq!(str_at(&rules[index], "id"), str_at(result, "ruleId"));
    }
    let fixed = results.iter().find(|r| r.get("fixes").is_some()).expect("a result with a fix");
    assert_eq!(str_at(fixed, "fixes.0.properties.applicability"), "safe");
}

#[test]
fn paths_limit_the_check_and_the_root_is_found_above_them() {
    let project = Project::new();
    project.write("tx0.toml", "[rules]\n\"tx0/go:self-assignment\" = \"error\"\n");
    project.write("src/a/main.go", GO_BAD);
    project.write("src/b/main.go", GO_BAD);
    project.write("lib/a.py", PY_BAD);
    let run = project
        .command()
        .args(["check", "--format", "agent", "a/main.go"])
        .current_dir(project.root().join("src"))
        .output()
        .unwrap();
    let run = Run::from(run);
    assert_eq!(run.code, Some(1), "{run:?}");
    assert!(
        run.stdout
            .starts_with("tx0: 1 finding (1 error) in 1 file; gate failed: findings 1 > 0\nsrc/a/main.go\n"),
        "the configuration at the root applies and paths are relative to it: {}",
        run.stdout
    );
    let two = project.tx0(&["check", "--format", "agent", "src", "lib/a.py"]);
    assert!(two.stdout.starts_with("tx0: 3 findings"), "{}", two.stdout);
    let human = project.tx0(&["check", "src/b"]);
    assert!(
        human.stdout.contains("1 finding in 1 file; 1 file checked"),
        "only the scope is checked: {}",
        human.stdout
    );

    let outside = project.outside("elsewhere.go");
    std::fs::write(&outside, GO_GOOD).unwrap();
    let root = project.root();
    let bad = project.tx0(&["check", "--root", root.to_str().unwrap(), outside.to_str().unwrap()]);
    assert_eq!(bad.code, Some(2), "{bad:?}");
    assert!(bad.stderr.contains("is outside the root"), "{}", bad.stderr);
}

#[test]
fn changed_reports_what_the_changes_introduced() {
    if !have_git() {
        return;
    }
    let project = Project::new();
    let before = "package main\n\nfunc f(a int) int {\n\tx := a\n\tx = x\n\tif a > 0 {\n\t\ta++\n\t}\n\treturn a + x\n}\n";
    project.write("main.go", before);
    project.write("other.go", "package main\n\nfunc g(b bool) bool { return b && b }\n");
    let fresh = project.tx0(&["check", "--format", "agent", "--changed"]);
    assert_eq!(fresh.code, Some(2), "outside a repository: {fresh:?}");
    committed(&project);
    let clean = project.tx0(&["check", "--format", "agent", "--changed"]);
    assert_eq!(clean.code, Some(0), "{clean:?}");
    assert_eq!(clean.stdout, "tx0: no findings; gate passed\n");

    // A new condition compares a with itself; the old finding moves and is not new.
    let after = "package main\n\nfunc f(a int) int {\n\tif a > 0 && a > 0 {\n\t\ta++\n\t}\n\tx := a\n\tx = x\n\treturn a + x\n}\n";
    project.write("main.go", after);
    let changed = project.tx0(&["check", "--format", "agent", "--changed"]);
    assert_eq!(changed.code, Some(1), "{changed:?}");
    assert!(changed.stdout.contains("tx0/go:identical-operands"), "{}", changed.stdout);
    assert!(!changed.stdout.contains("self-assignment"), "moved code is not new: {}", changed.stdout);
    assert!(!changed.stdout.contains("other.go"), "{}", changed.stdout);
    let since = project.tx0(&["check", "--format", "agent", "--since", "HEAD"]);
    assert_eq!(since.stdout, changed.stdout);
}

#[test]
fn changed_files_alone_do_not_make_exports_look_never_imported() {
    if !have_git() {
        return;
    }
    // `cn` is imported through the alias `@/lib/utils` by a file that is not changed.
    let project = Project::new();
    project
        .write("tsconfig.json", r#"{ "compilerOptions": { "baseUrl": ".", "paths": { "@/*": ["./*"] } } }"#);
    project.write(
        "lib/utils.ts",
        "export function cn(a: string): string {\n  return a;\n}\nexport const x = 1;\n",
    );
    project.write("components/a.tsx", "import { cn } from \"@/lib/utils\";\n\nexport const A = cn(\"a\");\n");
    committed(&project);
    project.write(
        "lib/utils.ts",
        "export function cn(a: string): string {\n  return a.trim();\n}\nexport const x = 1;\n",
    );
    project.write("lib/rel.ts", "export const y = 1;\nexport const z = 2;\n");
    project.write(
        "lib/other.ts",
        "import { x } from \"./utils\";\nimport { y } from \"./rel\";\n\nexport const sum = x + y;\n",
    );
    let rule = "tx0/ts:export-never-imported";
    let changed = project.tx0(&["check", "--changed", "--tier", "strict", "--format", "json"]);
    assert!(
        !changed.stdout.contains(rule),
        "a check of the changed files does not see every import: {changed:?}"
    );
    // A check of the whole tree sees them all: the alias keeps `cn` quiet, and `z` is reported.
    let full = project.tx0(&["check", "--tier", "strict", "--format", "json"]);
    let reported: Vec<String> = full
        .stdout
        .lines()
        .map(json)
        .filter(|f| str_at(f, "rule") == rule)
        .map(|f| str_at(&f, "message").to_owned())
        .collect();
    assert_eq!(reported, ["`z` is exported, but no module of the project imports it"], "{full:?}");
}

#[test]
fn changed_in_a_repository_without_commits_reports_everything() {
    if !have_git() {
        return;
    }
    let project = Project::new();
    project.write("main.go", GO_BAD);
    project.git(&["init", "-q"]);
    let run = project.tx0(&["check", "--format", "agent", "--changed"]);
    assert_eq!(run.code, Some(1), "{run:?}");
    assert!(run.stdout.contains("tx0/go:self-assignment"), "{}", run.stdout);
}

#[test]
fn delta_shows_the_effect_of_an_edit() {
    let project = Project::new();
    project.write("a.go", GO_BAD);
    project.write("b.go", GO_GOOD);
    let first = project.tx0(&["check", "--format", "agent", "--delta"]);
    assert!(
        first.stdout.starts_with("tx0: 1 finding (1 warning) in 1 file; since the last run 1 new, 0 fixed;"),
        "{}",
        first.stdout
    );
    let id = ids(&first.stdout).remove(0);
    assert!(first.stdout.contains(&format!("  new {id} 5:2 ")), "{}", first.stdout);

    project.write("a.go", GO_GOOD);
    project.write("b.go", GO_BAD.replace('x', "y"));
    let second = project.tx0(&["check", "--format", "agent", "--delta"]);
    assert!(
        second.stdout.starts_with("tx0: 1 finding (1 warning) in 1 file; since the last run 1 new, 1 fixed;"),
        "{}",
        second.stdout
    );
    assert!(
        second.stdout.contains(&format!(
            "fixed since the last run:\n  {id} a.go:5:2 tx0/go:self-assignment `x` is assigned to itself\n"
        )),
        "{}",
        second.stdout
    );

    let unchanged = project.tx0(&["check", "--format", "json", "--delta"]);
    let lines: Vec<_> = unchanged.stdout.lines().map(json).collect();
    assert_eq!(lines.len(), 1);
    assert_eq!(str_at(&lines[0], "status"), "open");

    // A check of part of the tree keeps what the record says about the rest.
    project.write("b.go", GO_GOOD);
    let scoped = project.tx0(&["check", "--format", "agent", "--delta", "a.go"]);
    assert!(
        scoped.stdout.starts_with("tx0: no findings; since the last run 0 new, 0 fixed"),
        "{}",
        scoped.stdout
    );
    let whole = project.tx0(&["check", "--format", "agent", "--delta"]);
    assert!(whole.stdout.contains("0 new, 1 fixed"), "{}", whole.stdout);
}

#[test]
fn a_renamed_file_keeps_its_ids_and_a_copy_is_new() {
    let project = Project::new();
    project.write("a.go", GO_BAD);
    let first = project.tx0(&["check", "--format", "agent", "--delta"]);
    let id = ids(&first.stdout).remove(0);

    std::fs::rename(project.root().join("a.go"), project.root().join("moved.go")).unwrap();
    let renamed = project.tx0(&["check", "--format", "agent", "--delta"]);
    assert!(renamed.stdout.contains("since the last run 0 new, 0 fixed"), "{}", renamed.stdout);
    assert_eq!(ids(&renamed.stdout), std::slice::from_ref(&id));

    // A copy in another file gives both copies longer ids that start like the old one, and
    // the old id names both.
    project.write("copy.go", GO_BAD);
    let copied = project.tx0(&["check", "--format", "agent", "--delta"]);
    assert!(copied.stdout.contains("since the last run 1 new, 0 fixed"), "{}", copied.stdout);
    let both = ids(&copied.stdout);
    assert_eq!(both.len(), 2);
    assert!(both.iter().all(|b| b.len() > id.len() && b[..8] == id[..8]), "{both:?}");
    assert!(copied.stdout.contains(&format!("  new {} ", both[0])), "{}", copied.stdout);
    let explain = project.tx0(&["explain", &id]);
    assert!(explain.stderr.contains("matches several findings"), "{}", explain.stderr);
    assert!(
        explain.stderr.contains(&format!("{} (tx0/go:self-assignment in copy.go)", both[0])),
        "{}",
        explain.stderr
    );
    let lowercase = project.tx0(&["explain", &both[1].to_lowercase()]);
    assert!(
        lowercase.stdout.starts_with(&format!("finding {} in moved.go\n", both[1])),
        "{}",
        lowercase.stdout
    );
}

#[test]
fn the_short_id_of_copies_checked_one_at_a_time_changes_neither_copy() {
    let project = Project::new();
    project.write("tx0.toml", "");
    project.write("a/main.go", GO_BAD);
    project.write("b/main.go", GO_BAD);
    // The first copy checked alone has the short id; its check records it, so the check of
    // the second knows of the copy and shows the longer id.
    let a = ids(&project.tx0(&["check", "a/main.go", "--format", "agent"]).stdout);
    let b = ids(&project.tx0(&["check", "b/main.go", "--format", "agent"]).stdout);
    assert_eq!(a[0].len(), tx0_diagnostics::ID_LENGTH);
    assert_eq!(b[0].len(), tx0_diagnostics::ID_LENGTH + tx0_diagnostics::PATH_SYMBOLS);
    assert_eq!(a[0][..8], b[0][..8]);
    let id = a[0].clone();
    for command in [
        vec!["suppress", id.as_str(), "--reason", "test"],
        vec!["fix", "--finding", id.as_str()],
        vec!["explain", id.as_str()],
    ] {
        let run = project.tx0(&command);
        assert_eq!(run.code, Some(2), "{command:?}: {run:?}");
        assert!(run.stderr.contains("matches several findings"), "{command:?}: {}", run.stderr);
        for path in ["a/main.go", "b/main.go"] {
            assert!(run.stderr.contains(&format!("in {path})")), "{command:?}: {}", run.stderr);
            assert_eq!(project.read(path), GO_BAD, "{command:?} changed {path}");
        }
    }
    // The longer id the check of the second copy showed names it alone.
    let run = project.tx0(&["suppress", &b[0], "--reason", "test"]);
    assert_eq!(run.code, Some(0), "{run:?}");
    assert_eq!(project.read("a/main.go"), GO_BAD);
    assert_ne!(project.read("b/main.go"), GO_BAD);
}

#[test]
fn the_longer_id_of_a_copy_names_it_in_every_scope() {
    let project = Project::new();
    project.write("tx0.toml", "");
    project.write("a/main.go", GO_BAD);
    project.write("b/main.go", GO_BAD);
    let long = ids(&project.tx0(&["check", "--format", "agent"]).stdout);
    assert_eq!(long.len(), 2);
    assert!(long.iter().all(|id| id.len() == tx0_diagnostics::ID_LENGTH + tx0_diagnostics::PATH_SYMBOLS));
    let names = |id: &str, path: &str| {
        let run = project.tx0(&["explain", id]);
        assert_eq!(run.code, Some(0), "{run:?}");
        assert!(run.stdout.contains(&format!(" in {path}\n")), "{id}: {}", run.stdout);
    };
    names(&long[1], "b/main.go");
    // After a check of the other copy alone, which knows the copy from the record.
    let one = ids(&project.tx0(&["check", "a/main.go", "--format", "agent"]).stdout);
    assert_eq!(one, long[..1]);
    names(&long[0], "a/main.go");
    names(&long[1], "b/main.go");
    // After the other copy is gone, when the whole check shows the short id.
    std::fs::remove_file(project.root().join("a/main.go")).unwrap();
    let alone = ids(&project.tx0(&["check", "--format", "agent"]).stdout);
    assert_eq!(alone[0].len(), tx0_diagnostics::ID_LENGTH);
    assert_eq!(alone[0][..8], long[1][..8]);
    names(&long[1], "b/main.go");
    let missing = project.tx0(&["explain", &long[0]]);
    assert_eq!(missing.code, Some(2), "{missing:?}");
    let run = project.tx0(&["suppress", &long[1], "--reason", "test"]);
    assert_eq!(run.code, Some(0), "{run:?}");
    assert_ne!(project.read("b/main.go"), GO_BAD);
}

#[test]
fn ids_of_copies_from_a_check_with_another_tier_are_resolved_the_same_way() {
    let project = Project::new();
    project.write("tx0.toml", "");
    project.write("a/p.go", GO_STRICT);
    project.write("b/p.go", GO_STRICT);
    // The findings come from rules that the configuration does not turn on.
    assert!(ids(&project.tx0(&["check", "--format", "agent"]).stdout).is_empty());
    let short = ids(&project.tx0(&["check", "a/p.go", "--tier", "all", "--format", "agent"]).stdout);
    assert!(!short.is_empty());
    let _ = project.tx0(&["check", "b/p.go", "--tier", "all", "--format", "agent"]);
    let run = project.tx0(&["explain", &short[0]]);
    assert_eq!(run.code, Some(2), "{run:?}");
    assert!(run.stderr.contains("matches several findings"), "{}", run.stderr);
    assert!(run.stderr.contains("in a/p.go)") && run.stderr.contains("in b/p.go)"), "{}", run.stderr);
    let long = ids(&project.tx0(&["check", "--tier", "all", "--format", "agent"]).stdout);
    let last = long.last().unwrap();
    assert!(last.len() > tx0_diagnostics::ID_LENGTH, "{long:?}");
    let run = project.tx0(&["explain", last]);
    assert_eq!(run.code, Some(0), "{run:?}");
    assert!(run.stdout.contains(" in b/p.go\n"), "{}", run.stdout);
}

/// The ids in any output: words of capital letters and digits that end in their check symbol.
fn ids_in(text: &str) -> Vec<String> {
    text.split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|w| {
            w.len() >= tx0_diagnostics::ID_LENGTH
                && w.bytes().all(|b| b.is_ascii_uppercase() || b.is_ascii_digit())
        })
        .filter(|w| tx0_diagnostics::is_well_formed(w))
        .map(str::to_owned)
        .collect()
}

/// A tree with the same finding committed in `a/main.go` and about to be added to
/// `b/main.go`, as when an agent writes code that is already somewhere else.
fn copy_about_to_be_made() -> Project {
    let project = Project::new();
    project.write("tx0.toml", "");
    project.write("a/main.go", GO_BAD);
    project.write("b/main.go", GO_GOOD);
    committed(&project);
    project
}

#[test]
fn after_a_whole_check_the_hook_shows_the_longer_id_of_a_new_copy() {
    if !have_git() {
        return;
    }
    let project = copy_about_to_be_made();
    let whole = ids(&project.tx0(&["check", "--format", "agent"]).stdout);
    assert_eq!(whole.len(), 1);
    assert_eq!(whole[0].len(), tx0_diagnostics::ID_LENGTH, "a/main.go alone has the short id");
    project.write("b/main.go", GO_BAD);
    let hook = project.tx0(&["hook", "b/main.go"]);
    assert_eq!(hook.code, Some(2), "{hook:?}");
    let shown = ids_in(&hook.stderr);
    assert_eq!(shown.len(), 1, "{}", hook.stderr);
    let id = &shown[0];
    assert_eq!(id.len(), tx0_diagnostics::ID_LENGTH + tx0_diagnostics::PATH_SYMBOLS, "{}", hook.stderr);
    assert_eq!(id[..8], whole[0][..8]);
    // The short id names both copies, in whatever order the checks ran.
    for command in
        [vec!["explain", whole[0].as_str()], vec!["suppress", whole[0].as_str(), "--reason", "test"]]
    {
        let run = project.tx0(&command);
        assert_eq!(run.code, Some(2), "{command:?}: {run:?}");
        assert!(
            run.stderr.contains("in a/main.go)") && run.stderr.contains("in b/main.go)"),
            "{}",
            run.stderr
        );
    }
    assert_eq!(project.read("a/main.go"), GO_BAD);
    // The id the hook showed names the copy it was shown for.
    let explain = project.tx0(&["explain", id]);
    assert!(explain.stdout.starts_with(&format!("finding {id} in b/main.go\n")), "{explain:?}");
    let run = project.tx0(&["suppress", id, "--reason", "test"]);
    assert_eq!(run.code, Some(0), "{run:?}");
    assert_eq!(project.read("a/main.go"), GO_BAD);
    assert_ne!(project.read("b/main.go"), GO_BAD);
}

#[test]
fn check_changed_shows_the_longer_id_of_a_new_copy() {
    if !have_git() {
        return;
    }
    let project = copy_about_to_be_made();
    let _ = project.tx0(&["check", "--format", "agent"]);
    project.write("b/main.go", GO_BAD);
    let changed = ids(&project.tx0(&["check", "--changed", "--format", "agent"]).stdout);
    assert_eq!(changed.len(), 1);
    assert_eq!(changed[0].len(), tx0_diagnostics::ID_LENGTH + tx0_diagnostics::PATH_SYMBOLS);
    let run = project.tx0(&["suppress", &changed[0], "--reason", "test"]);
    assert_eq!(run.code, Some(0), "{run:?}");
    assert_eq!(project.read("a/main.go"), GO_BAD);
    assert_ne!(project.read("b/main.go"), GO_BAD);
}

#[test]
fn the_short_id_a_hook_showed_names_both_copies_once_a_check_found_the_other() {
    if !have_git() {
        return;
    }
    let project = copy_about_to_be_made();
    project.write("b/main.go", GO_BAD);
    // No check of the tree before: the hook knows of no copy and shows the short id.
    let hook = project.tx0(&["hook", "b/main.go"]);
    let shown = ids_in(&hook.stderr);
    assert_eq!(shown.len(), 1, "{}", hook.stderr);
    let short = &shown[0];
    assert_eq!(short.len(), tx0_diagnostics::ID_LENGTH);
    // Nothing knows of the other copy yet: the id names the copy it was shown for.
    let explain = project.tx0(&["explain", short]);
    assert!(explain.stdout.starts_with(&format!("finding {short} in b/main.go\n")), "{explain:?}");
    // A check of the tree finds the other copy, and the short id names both from then on.
    let _ = project.tx0(&["check", "--format", "agent"]);
    for command in [vec!["explain", short.as_str()], vec!["suppress", short.as_str(), "--reason", "test"]] {
        let run = project.tx0(&command);
        assert_eq!(run.code, Some(2), "{command:?}: {run:?}");
        assert!(
            run.stderr.contains("in a/main.go)") && run.stderr.contains("in b/main.go)"),
            "{}",
            run.stderr
        );
    }
    assert_eq!(project.read("a/main.go"), GO_BAD);
    assert_eq!(project.read("b/main.go"), GO_BAD);
    // The ids of the whole check, and the ones 0.1.1 gave the copies (the shortest prefix of the
    // same stream that tells them apart), name one copy each.
    let long = ids(&project.tx0(&["check", "--format", "agent"]).stdout);
    for (id, path) in long.iter().zip(["a/main.go", "b/main.go"]) {
        let explain = project.tx0(&["explain", id]);
        assert!(explain.stdout.contains(&format!(" in {path}\n")), "{explain:?}");
    }
    if long[0].as_bytes()[8] != long[1].as_bytes()[8] {
        for (id, path) in long.iter().zip(["a/main.go", "b/main.go"]) {
            let old = tx0_diagnostics::ALPHABET
                .iter()
                .map(|&c| format!("{}{}", &id[..9], char::from(c)))
                .find(|old| tx0_diagnostics::is_well_formed(old))
                .unwrap();
            let explain = project.tx0(&["explain", &old]);
            assert!(explain.stdout.contains(&format!(" in {path}\n")), "{old}: {explain:?}");
        }
    }
}

#[test]
fn a_check_with_fewer_rules_leaves_the_copy_a_hook_reported() {
    if !have_git() {
        return;
    }
    // The order of the report: a check with every rule, an edit that copies a line of
    // settings, the hook, a check of the changes with the project's rules, which do not
    // include the hook's hint, then the id the hook showed.
    let settings = |debug: bool| {
        format!(
            "from .base import *\n\n{}ALLOWED_HOSTS = [\"x\"]\n",
            if debug { "DEBUG = True\n" } else { "" }
        )
    };
    let project = Project::new();
    project.write("proj/settings/__init__.py", "");
    project.write("proj/settings/base.py", "import os\n\nSECRET_KEY = os.environ[\"S\"]\n\nDEBUG = True\n");
    project.write("proj/settings/production.py", settings(false));
    committed(&project);
    let _ = project.tx0(&["check", "--tier", "all", "--format", "agent"]);
    project.write("proj/settings/production.py", settings(true));
    let hook = project.tx0(&["hook", "proj/settings/production.py"]);
    let shown = ids_in(&format!("{}{}", hook.stdout, hook.stderr));
    assert_eq!(shown.len(), 1, "{hook:?}");
    let id = &shown[0];
    assert_eq!(id.len(), tx0_diagnostics::ID_LENGTH + tx0_diagnostics::PATH_SYMBOLS, "{hook:?}");
    let _ = project.tx0(&["check", "--changed"]);
    let short = tx0_diagnostics::ALPHABET
        .iter()
        .map(|&c| format!("{}{}", &id[..8], char::from(c)))
        .find(|short| tx0_diagnostics::is_well_formed(short))
        .unwrap();
    let refused = project.tx0(&["suppress", &short, "--reason", "test"]);
    assert_eq!(refused.code, Some(2), "{refused:?}");
    assert!(
        refused.stderr.contains("in proj/settings/base.py)")
            && refused.stderr.contains("in proj/settings/production.py)"),
        "{}",
        refused.stderr
    );
    let run = project.tx0(&["suppress", id, "--reason", "test"]);
    assert_eq!(run.code, Some(0), "{run:?}");
    assert!(run.stdout.contains("at proj/settings/production.py:"), "{}", run.stdout);
    assert!(!project.read("proj/settings/base.py").contains("tx0:"));
}

#[test]
fn the_gate_decides_the_exit_code() {
    let project = Project::new();
    project.write("tx0.toml", format!("{}\n[gate]\nerrors = 0\nwarnings = 2\n", common::ALL_TIER));
    project.write("p.go", GO_STRICT);
    let pass = project.tx0(&["check"]);
    assert_eq!(pass.code, Some(0), "two warnings are allowed: {pass:?}");
    assert!(pass.stdout.ends_with("gate passed\n"), "{}", pass.stdout);
    project.write("main.go", GO_BAD);
    let fail = project.tx0(&["check", "--format", "agent"]);
    assert_eq!(fail.code, Some(1));
    assert!(
        fail.stdout.starts_with("tx0: 3 findings (3 warnings) in 2 files; gate failed: warnings 3 > 2\n"),
        "{}",
        fail.stdout
    );
    let errors = project.tx0(&["check", "--level", "error"]);
    assert_eq!(errors.code, Some(0), "levels below error are not reported: {errors:?}");
    project.write("tx0.toml", "[gate]\nwarnings = -1\n");
    assert_eq!(project.tx0(&["check"]).code, Some(2));
}

#[test]
fn a_baseline_keeps_known_findings_out_of_new() {
    let project = Project::new();
    project.write("old.go", GO_BAD);
    let written = project.tx0(&["baseline"]);
    assert_eq!(written.code, Some(0), "{written:?}");
    assert!(written.stdout.starts_with("wrote 1 finding to "), "{}", written.stdout);
    assert_eq!(project.read("tx0-baseline.txt").lines().count(), 1);
    project.write("new.go", GO_BAD.replace('x', "z"));
    let new = project.tx0(&["check", "--format", "agent", "--new"]);
    assert!(
        new.stdout.starts_with("tx0: 1 finding (1 warning) in 1 file; 1 more in the baseline;"),
        "{}",
        new.stdout
    );
    assert!(new.stdout.contains("\nnew.go\n") && !new.stdout.contains("old.go"), "{}", new.stdout);
    let missing = project.tx0(&["check", "--new", "--baseline", "nope.txt"]);
    assert_eq!(missing.code, Some(2), "{missing:?}");
    assert!(missing.stderr.contains("`tx0 baseline` writes one"), "{}", missing.stderr);
}

#[test]
fn limits_keep_the_most_severe_findings() {
    let project = Project::new();
    project.write("tx0.toml", format!("{}\"tx0/go:self-assignment\" = \"error\"\n", common::ALL_TIER));
    project.write("a.go", GO_STRICT);
    project.write("b.go", GO_BAD);
    let run = project.tx0(&["check", "--format", "agent", "--max-findings", "1"]);
    assert!(
        run.stdout
            .starts_with("tx0: 3 findings (1 error, 2 warnings) in 2 files; 2 not shown (--max-findings 1);"),
        "{}",
        run.stdout
    );
    assert_eq!(ids(&run.stdout).len(), 1);
    assert!(run.stdout.contains(" error tx0/go:self-assignment "), "{}", run.stdout);
    let human = project.tx0(&["check", "--max-findings", "2"]);
    assert!(human.stdout.contains("1 more findings not shown (--max-findings 2)\n"), "{}", human.stdout);
    let tier = project.tx0(&["check", "--format", "agent", "--tier", "default"]);
    assert!(tier.stdout.starts_with("tx0: 1 finding (1 error)"), "{}", tier.stdout);
}

#[test]
fn fixes_are_previewed_as_diffs_and_applied_by_id() {
    const JS: &str = "var a = 1;\nf(a);\n";
    let project = Project::new();
    project.write("tx0.toml", common::ALL_TIER);
    project.write("p.go", GO_STRICT);
    project.write("a.js", JS);
    let preview = project.tx0(&["fix", "--dry-run", "--diff", "--unsafe"]);
    assert_eq!(preview.code, Some(0), "{preview:?}");
    assert!(
        preview.stdout.contains(
            "--- a/p.go\n+++ b/p.go\n@@ -4,9 +4,8 @@\n \tswitch x {\n \tcase 1:\n \t\tx++\n-\t\tbreak\n \t}\n-\tif ok == true {\n+\tif ok {\n \t\treturn 1\n \t}\n \treturn x\n"
        ) && preview.stdout.contains("--- a/a.js\n+++ b/a.js\n"),
        "{}",
        preview.stdout
    );
    assert!(preview.stderr.contains("would fix 2 in p.go\n"), "{}", preview.stderr);
    assert_eq!(project.read("p.go"), GO_STRICT, "a dry run writes nothing");

    let agent = project.tx0(&["check", "--format", "agent"]);
    let line = agent.stdout.lines().find(|l| l.contains("tx0/ts:no-var")).expect("a no-var finding");
    let comparison = &ids(line)[0];
    let refused = project.tx0(&["fix", "--finding", comparison]);
    assert_eq!(refused.code, Some(2), "{refused:?}");
    assert!(
        refused.stdout.contains(&format!(
            "not fixed: {comparison}: its fix may change behaviour; apply it with --unsafe if it is right:\n--- a/a.js\n+++ b/a.js\n@@"
        )),
        "an unsafe fix needs --unsafe, as in the fix tool: {}",
        refused.stdout
    );
    assert_eq!(project.read("a.js"), JS);
    let one = project.tx0(&["fix", "--finding", comparison, "--unsafe"]);
    assert_eq!(one.code, Some(0), "{one:?}");
    assert_eq!(one.stdout, "fixed 1 in a.js\n1 fix applied in 1 file\n");
    assert!(!project.read("a.js").contains("var a") && project.read("p.go").contains("break"));
    let gone = project.tx0(&["fix", "--finding", comparison]);
    assert_eq!(gone.code, Some(2));
    assert!(gone.stderr.contains("no current finding has the id"), "{}", gone.stderr);
    let short = project.tx0(&["fix", "--finding", "ab"]);
    assert_eq!(short.code, Some(2));
    assert!(short.stderr.contains("is not a finding id"), "{}", short.stderr);
}

#[test]
fn suppressions_are_written_in_the_language_of_the_file() {
    let project = Project::new();
    project.write("a.py", PY_BAD);
    project.write("b.go", "package main\n\nfunc main() {\n\tx := 1\n\tx = x // keep\n\t_ = x\n}\n");
    let agent = project.tx0(&["check", "--format", "agent"]);
    let found = ids(&agent.stdout);
    assert_eq!(found.len(), 2, "{}", agent.stdout);

    let python =
        project.tx0(&["suppress", &found[0], "--reason", "a test of the rule", "--until", "2999-01-01"]);
    assert_eq!(python.code, Some(0), "{python:?}");
    assert_eq!(
        project.read("a.py"),
        "def f(x):\n    # tx0: ignore[tx0/python:identical-operands] reason=\"a test of the rule\" until=2999-01-01\n    return x or x\n"
    );
    assert!(
        python.stdout.starts_with(&format!("suppressed {} at a.py:2: # tx0: ignore[", found[0])),
        "{}",
        python.stdout
    );
    let go = project.tx0(&["suppress", &found[1], "--reason", "kept"]);
    assert_eq!(go.code, Some(0), "{go:?}");
    assert!(
        project
            .read("b.go")
            .contains("\t// tx0: ignore[tx0/go:self-assignment] reason=\"kept\"\n\tx = x // keep\n")
    );
    let after = project.tx0(&["check"]);
    assert_eq!(after.code, Some(0), "{after:?}");
    assert!(after.stdout.ends_with("2 findings suppressed\n"), "{}", after.stdout);

    for (args, message) in [
        (&["suppress", "abcd1234", "--reason", "x"][..], "no current finding"),
        (&["suppress", "abcd1234", "--reason", "say \"x\""], "without double quotes"),
        (&["suppress", "abcd1234", "--reason", "x", "--until", "tomorrow"], "YYYY-MM-DD"),
    ] {
        let run = project.tx0(args);
        assert_eq!(run.code, Some(2), "{args:?}: {run:?}");
        assert!(run.stderr.contains(message), "{args:?}: {}", run.stderr);
    }
}

#[test]
fn a_second_suppression_on_a_line_joins_or_goes_to_the_end() {
    let project = Project::new();
    project.write("tx0.toml", common::ALL_TIER);
    project.write("p.go", "package p\n\nfunc f(ok bool) bool {\n\treturn ok == true && ok == true\n}\n");
    let first = ids(&project.tx0(&["check", "--format", "agent"]).stdout);
    assert!(first.len() >= 2, "findings of two rules on one line: {first:?}");
    for _ in 0..first.len() {
        let Some(id) = ids(&project.tx0(&["check", "--format", "agent"]).stdout).first().cloned() else {
            break;
        };
        let run = project.tx0(&["suppress", &id, "--reason", "same"]);
        assert_eq!(run.code, Some(0), "{run:?}");
    }
    let text = project.read("p.go");
    assert!(text.contains("\t// tx0: ignore[tx0/go:"), "{text}");
    assert!(text.contains(", tx0/go:"), "the second rule joins the first suppression: {text}");
    assert_eq!(project.tx0(&["check"]).code, Some(0), "{text}");
}

/// Suppresses every finding of `path`, one at a time and with the reason of each turn, and
/// gives what `suppress` printed.
fn suppress_all(project: &Project, path: &str, reasons: &[&str]) -> Vec<String> {
    let mut printed = Vec::new();
    for reason in reasons {
        let Some(id) = ids(&project.tx0(&["check", "--format", "agent", path]).stdout).first().cloned()
        else {
            break;
        };
        let run = project.tx0(&["suppress", &id, "--reason", reason]);
        assert_eq!(run.code, Some(0), "{path}: {run:?}\n{}", project.read(path));
        printed.push(run.stdout);
    }
    printed
}

#[test]
fn suppressions_take_the_comment_syntax_of_each_file_type() {
    let project = Project::new();
    project.write("q.sql", "SELECT * FROM t WHERE a = NULL;\n");
    project.write("s.css", ".a { color: rgb(1, 2); z-index: 1.5; width: 10; }\n");
    project.write("p.html", "<!doctype html><html><body><img src=\"a.png\"><div id=\"a\"></div><div id=\"a\"></div></body></html>\n");
    project.write(
        "c.tsx",
        "export function C({ v }: { v: number }) {\n  return (\n    <div>\n      <button type=\"sumbit\">x</button>\n      {v === NaN ? 1 : 2}\n    </div>\n  )\n}\n",
    );
    let same = ["kept"; 6];
    suppress_all(&project, "q.sql", &same);
    assert!(project.read("q.sql").starts_with("-- tx0: ignore[tx0/sql:null-comparison] reason=\"kept\"\n"));
    // Several findings on one line share one comment.
    suppress_all(&project, "s.css", &same);
    let css = project.read("s.css");
    assert!(css.starts_with("/* tx0: ignore[tx0/css:") && css.contains(", tx0/css:"), "{css}");
    assert_eq!(css.lines().count(), 2, "{css}");
    suppress_all(&project, "p.html", &same);
    let html = project.read("p.html");
    assert!(html.contains("<!-- tx0: ignore[tx0/html:") && !html.contains("//"), "{html}");
    // In JSX children the comment is in braces, never `//`, which would be text.
    suppress_all(&project, "c.tsx", &same);
    let tsx = project.read("c.tsx");
    assert!(
        tsx.contains("      {/* tx0: ignore[tx0/ts:invalid-button-type] reason=\"kept\" */}\n      <button"),
        "{tsx}"
    );
    assert!(
        tsx.contains("      {/* tx0: ignore[tx0/ts:nan-equality-test] reason=\"kept\" */}\n      {v ==="),
        "{tsx}"
    );
    assert!(!tsx.contains("// tx0"), "{tsx}");
    let after = project.tx0(&["check"]);
    assert_eq!(after.code, Some(0), "{after:?}");
    assert!(after.stdout.ends_with("findings suppressed\n"), "{}", after.stdout);
}

#[test]
fn findings_on_one_line_with_different_reasons_get_a_comment_each() {
    let project = Project::new();
    project.write("s.css", ".a { color: rgb(1, 2); z-index: 1.5; width: 10; }\n");
    project.write(
        "p.html",
        "<html><body><img src=\"a.png\"><div id=\"a\"></div><div id=\"a\"></div></body></html>\n",
    );
    for path in ["s.css", "p.html"] {
        let printed = suppress_all(&project, path, &["one", "two", "three"]);
        assert!(printed.len() >= 2, "{printed:?}");
        let text = project.read(path);
        for reason in ["one", "two"] {
            assert!(text.contains(&format!("reason=\"{reason}\"")), "{text}");
        }
        assert_eq!(text.lines().count(), 2, "{text}");
    }
    let after = project.tx0(&["check"]);
    assert_eq!(after.code, Some(0), "{after:?}");
}

#[test]
fn hand_written_suppressions_in_jsx_and_sql_are_read_as_their_language_reads_comments() {
    let project = Project::new();
    project.write(
        "c.tsx",
        "export function C({ v }: { v: number }) {\n  return (\n    <div>\n      {/* tx0: ignore[tx0/ts:nan-equality-test] reason=\"by hand\" */}\n      {v === NaN ? 1 : 2}\n    </div>\n  )\n}\n",
    );
    project.write("q.sql", "SELECT 1;\n-- tx0: ignore[tx0/sql:null-comparison] reason=\"by hand\"\nSELECT * FROM t WHERE a = NULL;\n");
    let run = project.tx0(&["check"]);
    assert_eq!(run.code, Some(0), "{run:?}");
    assert!(run.stdout.ends_with("2 findings suppressed\n"), "{}", run.stdout);
    // `//` starts no comment in SQL, so it suppresses nothing there.
    project.write(
        "q.sql",
        "SELECT 1;\nSELECT * FROM t WHERE a = NULL; // tx0: ignore[tx0/sql:null-comparison] reason=\"x\"\n",
    );
    let run = project.tx0(&["check"]);
    assert!(run.stdout.ends_with("1 finding suppressed\n"), "{}", run.stdout);
}

const MANIFEST: &str = "<?xml version=\"1.0\" encoding=\"utf-8\"?>
<manifest xmlns:android=\"http://schemas.android.com/apk/res/android\"
    package=\"com.example\">
    <application
        android:debuggable=\"true\"
        android:allowBackup=\"true\"
        android:usesCleartextTraffic=\"true\"
        android:label=\"x\">
        <activity
            android:name=\".Main\"
            android:exported=\"true\" />
    </application>
</manifest>
";

#[test]
fn files_of_no_language_get_the_comment_of_their_type_or_none() {
    let project = Project::new();
    // Not a real key: random letters in the shape of one.
    let key = format!("AKIA{}", "NVR4HQ7UBRGEP7OW");
    let written = [
        (
            "prisma/schema.prisma",
            format!("model A {{\n  token String @default(\"{key}\")\n}}\n"),
            "  // tx0: ignore[",
        ),
        ("api/a.proto", format!("syntax = \"proto3\";\noption (k) = \"{key}\";\n"), "// tx0: ignore["),
        (
            "s.graphql",
            format!("type Q {{\n  a: String @deprecated(reason: \"{key}\")\n}}\n"),
            "  # tx0: ignore[",
        ),
        ("c.toml", format!("[a]\nkey = \"{key}\"\n"), "# tx0: ignore["),
        ("c.ini", format!("[a]\nkey = {key}\n"), "; tx0: ignore["),
        (".env", format!("A=1\nAWS_KEY={key}\n"), "# tx0: ignore["),
        ("a.properties", format!("aws.key={key}\n"), "# tx0: ignore["),
        ("a.cfg", format!("[a]\nkey = {key}\n"), "# tx0: ignore["),
        ("a.conf", format!("key {key}\n"), "# tx0: ignore["),
        ("q.sql", format!("SELECT '{key}';\n"), "-- tx0: ignore["),
        ("r.md", format!("# Setup\n\nSet the key to {key} first.\n"), "<!-- tx0: ignore["),
    ];
    let refused = [
        ("post.mdx", format!("# Post\n\nexport const config = {{ key: \"{key}\" }}\n")),
        ("notes.txt", format!("the key is {key}\n")),
        ("data.csv", format!("name,key\nprod,{key}\n")),
        ("f.json", format!("{{\n  \"key\": \"{key}\"\n}}\n")),
    ];
    for (path, text, _) in &written {
        project.write(path, text);
    }
    for (path, text) in &refused {
        project.write(path, text);
    }
    let agent = project.tx0(&["check", "--format", "agent"]).stdout;
    let id_in = |path: &str| -> String {
        let at = agent.lines().position(|l| l == path).unwrap_or_else(|| panic!("{path}: {agent}"));
        ids(&agent.lines().skip(at + 1).take(1).collect::<Vec<_>>().join("\n")).remove(0)
    };
    for (path, _, comment) in &written {
        let run = project.tx0(&["suppress", &id_in(path), "--reason", "a test fixture"]);
        assert_eq!(run.code, Some(0), "{path}: {run:?}");
        let text = project.read(path);
        assert!(text.lines().any(|l| l.starts_with(comment)), "{path}: {text}");
    }
    for (path, text) in &refused {
        let run = project.tx0(&["suppress", &id_in(path), "--reason", "a test fixture"]);
        assert_eq!(run.code, Some(2), "{path}: {run:?}");
        assert_eq!(&project.read(path), text, "nothing is written into {path}");
        assert!(run.stderr.contains("[[overrides]] entry"), "{path}: {}", run.stderr);
    }
    let after = project.tx0(&["check", "--format", "agent"]).stdout;
    for (path, _, _) in &written {
        assert!(!after.lines().any(|l| l == *path), "{path}: {after}");
    }
}

#[test]
fn suppressions_in_c_files_and_headers_are_block_comments() {
    let project = Project::new();
    let key = format!("AKIA{}", "NVR4HQ7UBRGEP7OW");
    let directive = "tx0: ignore[tx0/secrets:aws-access-key-id] reason=\"a test fixture\"";
    for path in ["z.c", "z.h"] {
        let text = format!("static const char *key = \"{key}\";\n");
        project.write(path, &text);
        let id = ids(&project.tx0(&["check", "--format", "agent", path]).stdout).remove(0);
        let run = project.tx0(&["suppress", &id, "--reason", "a test fixture"]);
        assert_eq!(run.code, Some(0), "{path}: {run:?}");
        let written = project.read(path);
        assert_eq!(written, format!("/* {directive} */\n{text}"), "{path}");
        assert!(!written.contains("//"), "{path}: {written}");
        let after = project.tx0(&["check", "--format", "agent", path]).stdout;
        assert!(ids(&after).is_empty(), "{path}: {after}");
    }
}

#[test]
fn a_suppression_before_a_define_covers_its_continued_lines() {
    let project = Project::new();
    let key = format!("AKIA{}", "NVR4HQ7UBRGEP7OW");
    let directive = "tx0: ignore[tx0/secrets:aws-access-key-id] reason=\"a test fixture\"";
    // C gets a block comment, which every C standard allows; C++ keeps `//`.
    for (path, comment) in [("a.cpp", format!("// {directive}")), ("b.c", format!("/* {directive} */"))] {
        let text = format!(
            "#define CREDENTIALS \\\n    \"{key}\", \\\n    \"user\"\n\nint main(void) {{ return 0; }}\n"
        );
        project.write(path, &text);
        let id = ids(&project.tx0(&["check", "--format", "agent", path]).stdout).remove(0);
        let run = project.tx0(&["suppress", &id, "--reason", "a test fixture"]);
        assert_eq!(run.code, Some(0), "{path}: {run:?}");
        assert_eq!(project.read(path), format!("{comment}\n{text}"), "{path}");
    }
    let after = project.tx0(&["check"]);
    assert_eq!(after.code, Some(0), "{after:?}");
}

#[test]
fn helm_and_twig_templates_get_template_comments() {
    let project = Project::new();
    let key = format!("AKIA{}", "NVR4HQ7UBRGEP7OW");
    let directive = "tx0: ignore[tx0/secrets:aws-access-key-id] reason=\"a test fixture\"";
    let cases = [
        (
            "charts/x/templates/_helpers.tpl",
            format!(
                "{{{{- define \"x.token\" -}}}}\n{{{{- .Values.apiToken | default \"{key}\" -}}}}\n{{{{- end -}}}}\n"
            ),
            format!("{{{{- /* {directive} */}}}}\n"),
        ),
        (
            "charts/x/templates/secret.yaml",
            format!(
                "apiVersion: v1\nkind: Secret\nmetadata:\n  name: {{{{ .Release.Name }}}}\nstringData:\n  token: {key}\n"
            ),
            format!("  {{{{- /* {directive} */}}}}\n"),
        ),
        (
            "templates/list.html.twig",
            format!("{{% extends 'base.html.twig' %}}\n{{% set key = '{key}' %}}\n"),
            format!("{{# {directive} #}}\n"),
        ),
    ];
    for (path, text, comment) in &cases {
        project.write(path, text);
        let agent = project.tx0(&["check", "--format", "agent", path]).stdout;
        let id = ids(&agent).remove(0);
        let run = project.tx0(&["suppress", &id, "--reason", "a test fixture"]);
        assert_eq!(run.code, Some(0), "{path}: {run:?}");
        let written = project.read(path);
        // Only the comment line is added, before the line with the key.
        let at = text.find(&key).map(|i| text[..i].rfind('\n').map_or(0, |n| n + 1)).unwrap();
        assert_eq!(written, format!("{}{comment}{}", &text[..at], &text[at..]), "{path}");
        let after = project.tx0(&["check", "--format", "agent", path]).stdout;
        assert!(ids(&after).is_empty(), "{path}: {after}");
    }
}

#[test]
fn explain_gives_the_comment_syntax_of_yaml() {
    let project = Project::new();
    let key = format!("AKIA{}", "NVR4HQ7UBRGEP7OW");
    project.write("config.yaml", format!("aws:\n  key: {key}\n"));
    let id = ids(&project.tx0(&["check", "--format", "agent"]).stdout).remove(0);
    let card = project.tx0(&["explain", &id]);
    assert!(
        card.stdout.contains("`# tx0: ignore[tx0/secrets:aws-access-key-id] reason=\"...\"`"),
        "{}",
        card.stdout
    );
    assert!(!card.stdout.contains("// tx0:"), "{}", card.stdout);
}

#[test]
fn markdown_code_blocks_get_no_comment() {
    let project = Project::new();
    let key = format!("AKIA{}", "NVR4HQ7UBRGEP7OW");
    let text = format!("# Setup\n\n```sh\nexport AWS_KEY={key}\n```\n");
    project.write("r.md", &text);
    let id = ids(&project.tx0(&["check", "--format", "agent"]).stdout).remove(0);
    let run = project.tx0(&["suppress", &id, "--reason", "a test fixture"]);
    assert_eq!(run.code, Some(2), "{run:?}");
    assert_eq!(project.read("r.md"), text);
    assert!(
        run.stderr.contains("in the whole file works, as line 1: `<!-- tx0: ignore-file["),
        "{}",
        run.stderr
    );
}

#[test]
fn findings_on_attributes_of_a_tag_over_several_lines_are_suppressed_before_the_tag() {
    let project = Project::new();
    project.write("tx0.toml", "tier = \"all\"\n");
    project.write("app/src/main/AndroidManifest.xml", MANIFEST);
    let path = "app/src/main/AndroidManifest.xml";
    let before = ids(&project.tx0(&["check", "--format", "agent"]).stdout);
    assert!(before.len() >= 4, "{before:?}");
    suppress_all(&project, path, &["fixture"; 8]);
    let text = project.read(path);
    // One comment before each tag; the attributes and the tags are unchanged.
    let application = text.find("    <application\n").unwrap();
    let above = &text[..application];
    assert!(
        above.ends_with("reason=\"fixture\" -->\n")
            && above.contains("    <!-- tx0: ignore[tx0/xml:android-debuggable")
            && above.contains("tx0/xml:android-cleartext-traffic"),
        "{text}"
    );
    assert!(text.contains("-->\n        <activity\n            android:name"), "{text}");
    assert!(
        text.lines().filter(|l| l.contains("tx0:")).all(|l| l.trim_start().starts_with("<!-- tx0: ignore[")),
        "{text}"
    );
    let without: String = text.lines().filter(|l| !l.contains("tx0:")).flat_map(|l| [l, "\n"]).collect();
    assert_eq!(without, MANIFEST, "only comment lines are added");
    let after = project.tx0(&["check"]);
    assert_eq!(after.code, Some(0), "{after:?}");
}

#[test]
fn a_suppression_before_a_tag_covers_its_attributes_and_not_its_children() {
    let project = Project::new();
    project.write("tx0.toml", "tier = \"all\"\n");
    let rules = "tx0/xml:android-debuggable, tx0/xml:android-exported-without-permission";
    let manifest = MANIFEST.replace(
        "    <application\n",
        &format!("    <!-- tx0: ignore[{rules}] reason=\"by hand\" -->\n    <application\n"),
    );
    project.write("AndroidManifest.xml", &manifest);
    let agent = project.tx0(&["check", "--format", "agent"]).stdout;
    assert!(!agent.contains("android-debuggable"), "{agent}");
    // The exported activity is a child of the element, not part of its start tag.
    assert!(agent.contains("android-exported-without-permission"), "{agent}");
    assert!(!agent.contains("tx0/core:suppression"), "{agent}");
}

#[test]
fn findings_inside_strings_over_several_lines_are_suppressed_where_the_string_starts() {
    let project = Project::new();
    // Not a real key: random letters in the shape of one.
    let key = format!("AKIA{}", "NVR4HQ7UBRGEP7OW");
    project
        .write("f.rs", format!("const FIXTURE: &str = r#\"\naws_key = \"{key}\"\n\"#;\n\nfn main() {{}}\n"));
    project.write("t.ts", format!("const s = `\nkey = {key}\n`;\nexport const t = 1;\n"));
    for path in ["f.rs", "t.ts"] {
        let id = ids(&project.tx0(&["check", "--format", "agent", path]).stdout).remove(0);
        let run = project.tx0(&["suppress", &id, "--reason", "a test fixture"]);
        assert_eq!(run.code, Some(0), "{path}: {run:?}");
        let text = project.read(path);
        assert!(
            text.starts_with("// tx0: ignore[tx0/secrets:aws-access-key-id] reason=\"a test fixture\"\n"),
            "{text}"
        );
        let inside = [format!("aws_key = \"{key}\""), format!("key = {key}")];
        assert!(text.lines().any(|l| inside.iter().any(|i| i == l)), "the string is unchanged: {text}");
    }
    let after = project.tx0(&["check"]);
    assert_eq!(after.code, Some(0), "{after:?}");
    assert!(after.stdout.ends_with("2 findings suppressed\n"), "{}", after.stdout);
}

#[test]
fn a_file_without_comments_gets_advice_that_works() {
    let project = Project::new();
    let key = format!("AKIA{}", "NVR4HQ7UBRGEP7OW");
    let json = format!("{{\n  \"key\": \"{key}\"\n}}\n");
    project.write("f.json", &json);
    let id = ids(&project.tx0(&["check", "--format", "agent"]).stdout).remove(0);
    let run = project.tx0(&["suppress", &id, "--reason", "a test fixture"]);
    assert_eq!(run.code, Some(2), "{run:?}");
    assert_eq!(project.read("f.json"), json, "nothing is written into JSON");
    assert!(run.stderr.contains("[[overrides]] entry: paths = [\"f.json\"]"), "{}", run.stderr);
    // The advice works.
    project.write(
        "tx0.toml",
        "[[overrides]]\npaths = [\"f.json\"]\nrules = { \"tx0/secrets:aws-access-key-id\" = \"off\" }\n",
    );
    let after = project.tx0(&["check"]);
    assert_eq!(after.code, Some(0), "{after:?}");
}

#[test]
fn suppression_mistakes_are_explained() {
    let project = Project::new();
    project.write("q.sql", "SELECT * FROM t WHERE a = NULL;\n");
    let id = ids(&project.tx0(&["check", "--format", "agent"]).stdout).remove(0);
    let past = project.tx0(&["suppress", &id, "--reason", "x", "--until", "2020-01-01"]);
    assert_eq!(past.code, Some(2), "{past:?}");
    assert!(past.stderr.contains("`2020-01-01` is in the past"), "{}", past.stderr);
    assert_eq!(project.read("q.sql"), "SELECT * FROM t WHERE a = NULL;\n");

    project.write(
        "q.sql",
        "-- tx0: ignore[tx0/sql:null-comparisn] reason=\"typo\"\nSELECT * FROM t WHERE a = NULL;\n",
    );
    let typo = project.tx0(&["check"]);
    assert!(
        typo.stdout.contains(
            "matches no finding: no rule `tx0/sql:null-comparisn` is installed; did you mean `tx0/sql:null-comparison`?"
        ),
        "{}",
        typo.stdout
    );
    project.write("q.sql", "-- tx0: ignore[*] reason=\"all\"\nSELECT * FROM t WHERE a = NULL;\n");
    let star = project.tx0(&["check"]);
    assert!(star.stdout.contains("`ignore-file[...]`"), "{}", star.stdout);

    for (rule, written) in [
        ("tx0/sql:null-comparison", "`-- tx0: ignore[tx0/sql:null-comparison] reason=\"...\"`"),
        ("tx0/css:unitless-length", "`/* tx0: ignore[tx0/css:unitless-length] reason=\"...\" */`"),
        ("tx0/html:duplicate-id", "`<!-- tx0: ignore[tx0/html:duplicate-id] reason=\"...\" -->`"),
        (
            "tx0/ts:nan-equality-test",
            "`{/* tx0: ignore[tx0/ts:nan-equality-test] reason=\"...\" */}` between JSX",
        ),
    ] {
        let card = project.tx0(&["explain", rule]);
        assert!(card.stdout.contains(written), "{rule}: {}", card.stdout);
    }
}

#[test]
fn explain_prints_cards_for_rules_and_findings() {
    let project = Project::new();
    project.write("main.go", GO_BAD);
    let rule = project.tx0(&["explain", "tx0/go:self-assignment"]);
    assert_eq!(rule.code, Some(0), "{rule:?}");
    assert!(rule.stdout.starts_with("tx0/go:self-assignment\nfinds: a value is assigned to itself\nlanguages: Go (.go)\ntier: default ("), "{}", rule.stdout);
    assert!(rule.stdout.contains("suppress: tx0 suppress ID --reason"), "{}", rule.stdout);
    let python = project.tx0(&["explain", "tx0/python:identical-operands"]);
    assert!(python.stdout.contains("`# tx0: ignore[tx0/python:identical-operands]"), "{}", python.stdout);

    let id = ids(&project.tx0(&["check", "--format", "agent"]).stdout).remove(0);
    let finding = project.tx0(&["explain", &id]);
    assert_eq!(finding.code, Some(0), "{finding:?}");
    assert!(
        finding
            .stdout
            .starts_with(&format!("finding {id} in main.go\n  {id} 5:2 warning tx0/go:self-assignment")),
        "{}",
        finding.stdout
    );
    assert!(finding.stdout.contains("\ntx0/go:self-assignment\nfinds: "), "{}", finding.stdout);
    assert!(finding.stdout.contains("fix (safe): remove the assignment"), "{}", finding.stdout);
    assert!(finding.stdout.ends_with(&format!("suppress this one: tx0 suppress {id} --reason \"...\"\n")));

    let typo = project.tx0(&["explain", "tx0/go:self-asignment"]);
    assert_eq!(typo.code, Some(2));
    assert!(typo.stderr.contains("did you mean `tx0/go:self-assignment`?"), "{}", typo.stderr);
}

#[test]
fn hooks_report_new_findings_of_edited_files() {
    if !have_git() {
        return;
    }
    let project = Project::new();
    project.write("old.go", GO_BAD);
    project.write("README.md", "text\n");
    committed(&project);
    let payload = |path: &str| {
        format!(
            r#"{{"session_id":"s","cwd":"{}","hook_event_name":"PostToolUse","tool_name":"Edit","tool_input":{{"file_path":"{}","old_string":"a","new_string":"b"}}}}"#,
            // Strings in JSON: Windows paths have backslashes, which need escaping.
            project.root().display().to_string().replace('\\', "\\\\"),
            path.replace('\\', "\\\\")
        )
    };
    let old = project.tx0_with_input(&["hook"], payload("old.go").as_bytes());
    assert_eq!(old.code, Some(0), "a finding that was committed is not new: {old:?}");
    assert!(old.stdout.is_empty() && old.stderr.is_empty());

    project.write("old.go", GO_BAD.replace("\t_ = x\n", "\t_ = x\n\ty := 2\n\ty = y\n\t_ = y\n"));
    let edited = project.tx0_with_input(&["hook"], payload("old.go").as_bytes());
    assert_eq!(edited.code, Some(2), "{edited:?}");
    assert!(edited.stdout.is_empty());
    assert!(
        edited.stderr.starts_with(
            "tx0: 1 new problem (1 warning) in 1 file; 1 found before your changes, not shown\nold.go\n"
        ),
        "{}",
        edited.stderr
    );
    assert!(
        edited.stderr.contains("`y` is assigned to itself") && !edited.stderr.contains("`x`"),
        "{}",
        edited.stderr
    );

    let absolute = project.root().join("new.go");
    project.write("new.go", GO_BAD);
    let new = project.tx0_with_input(&["hook"], payload(absolute.to_str().unwrap()).as_bytes());
    assert_eq!(new.code, Some(2), "{new:?}");
    let by_argument = project.tx0(&["hook", "new.go"]);
    assert_eq!(by_argument.code, Some(2));
    assert_eq!(by_argument.stderr, new.stderr);

    for input in [
        payload("README.md"),
        payload("gone.go"),
        r#"{"tool_name":"Bash","tool_input":{"command":"ls"}}"#.to_owned(),
        String::new(),
    ] {
        let run = project.tx0_with_input(&["hook"], input.as_bytes());
        assert_eq!(run.code, Some(0), "{input}: {run:?}");
        assert!(run.stderr.is_empty(), "{input}: {}", run.stderr);
    }
    let broken = project.tx0_with_input(&["hook"], b"{not json");
    assert_eq!(broken.code, Some(1), "a failure does not block the agent: {broken:?}");
    project.write("tx0.toml", "tier = 3\n");
    let config = project.tx0_with_input(&["hook"], payload("old.go").as_bytes());
    assert_eq!(config.code, Some(0), "the agent is told, not blocked: {config:?}");
    assert!(config.stdout.contains("tx0 is not checking: tx0.toml: "), "{config:?}");
}

#[test]
fn init_shows_the_configuration_for_agents_without_writing_on_a_dry_run() {
    let project = Project::new();
    let run = project.tx0(&["init", "--agents", "--client", "claude", "--dry-run"]);
    assert_eq!(run.code, Some(0), "{run:?}");
    for part in [
        "+++ b/.claude/settings.json",
        "\"PostToolUse\"",
        "\"command\": \"tx0 hook\"",
        "\"command\": \"tx0 hook --before\"",
        "+++ b/.mcp.json",
        "\"mcpServers\"",
        "## Static analysis with tx0",
        "check_changed",
    ] {
        assert!(run.stdout.contains(part), "{part}: {}", run.stdout);
    }
    assert!(!project.root().join(".claude").exists(), "nothing is written");
    assert!(!project.root().join("tx0.toml").exists());
}

/// Ids of findings stay the same when unrelated code changes around them.
#[test]
fn ids_survive_unrelated_edits() {
    let project = Project::new();
    for_each_seed(12, |seed| {
        let mut rng = Rng::new(seed);
        let functions = 1 + rng.below(4);
        let body = |i: u64| format!("func f{i}() {{\n\tx := {i}\n\tx = x\n\t_ = x\n}}\n");
        let mut original = String::from("package main\n\n");
        for i in 0..functions {
            original.push_str(&body(i));
            original.push('\n');
        }
        project.write("main.go", &original);
        let before = ids(&project.tx0(&["check", "--format", "agent"]).stdout);
        assert_eq!(before.len(), usize::try_from(functions).unwrap());
        // Unrelated edits: comments, blank lines, new functions without findings, indentation.
        let mut edited = String::new();
        for line in original.lines() {
            match rng.below(5) {
                0 => edited.push_str("// a comment\n"),
                1 => edited.push('\n'),
                2 if line.is_empty() => edited.push_str("func extra() {}\n"),
                _ => {}
            }
            if rng.below(3) == 0 && line.starts_with('\t') {
                edited.push_str(&line.replacen('\t', "\t ", 1));
            } else {
                edited.push_str(line);
            }
            edited.push('\n');
        }
        project.write("main.go", &edited);
        let after = ids(&project.tx0(&["check", "--format", "agent"]).stdout);
        assert_eq!(before, after, "seed {seed}:\n{edited}");
        // Renaming the file keeps them too.
        std::fs::rename(project.root().join("main.go"), project.root().join("renamed.go")).unwrap();
        let renamed = ids(&project.tx0(&["check", "--format", "agent"]).stdout);
        std::fs::remove_file(project.root().join("renamed.go")).unwrap();
        assert_eq!(before, renamed, "seed {seed}");
    });
}

/// The same tree gives the same bytes, with a cold cache, a warm one and another one.
#[test]
fn output_is_byte_identical_across_caches() {
    let project = Project::new();
    project.write("tx0.toml", common::ALL_TIER);
    for i in 0..30 {
        project.write(&format!("d{}/f{i}.go", i % 4), if i % 3 == 0 { GO_STRICT } else { GO_BAD });
        project.write(&format!("d{}/m{i}.py", i % 3), PY_BAD);
    }
    for format in ["agent", "json", "sarif", "human"] {
        let cold = project.tx0(&["check", "--format", format]);
        let warm = project.tx0(&["check", "--format", format]);
        let other = project
            .command()
            .args(["check", "--format", format])
            .env("TX0_CACHE", project.outside("other-cache"))
            .output()
            .unwrap();
        let other = Run::from(other);
        if format == "human" {
            // The summary line counts cache hits.
            let strip =
                |s: &str| s.lines().filter(|l| !l.contains("from the cache")).collect::<Vec<_>>().join("\n");
            assert_eq!(strip(&cold.stdout), strip(&warm.stdout));
            assert_eq!(strip(&cold.stdout), strip(&other.stdout));
        } else {
            assert_eq!(cold.stdout, warm.stdout, "{format}");
            assert_eq!(cold.stdout, other.stdout, "{format}");
        }
    }
}

/// The steps a run with `--timings` reports.
fn steps(run: &Run) -> Vec<&str> {
    run.stderr.lines().filter_map(|line| line.split_once(": ").map(|(step, _)| step)).collect()
}

/// A check of one file keeps its findings beside the last-run record. A check of the whole
/// tree after it, with every file as the kept report saw it, still takes the report, and
/// leaves the record as a check of the whole tree would.
#[test]
fn a_check_of_one_file_leaves_the_kept_report_usable() {
    let project = Project::new();
    for i in 0..4 {
        project.write(&format!("d/f{i}.go"), GO_BAD);
    }
    let timed = |args: &[&str]| project.tx0(&[args, &["--timings"]].concat());
    let first = timed(&["check", "--format", "agent"]);
    project.tx0(&["check", "d/f1.go"]);
    let after = timed(&["check", "--format", "agent"]);
    assert_eq!(after.stdout, first.stdout);
    assert!(steps(&after).contains(&"load report"), "{}", after.stderr);
    assert!(!steps(&after).contains(&"check"), "{}", after.stderr);
    for id in ids(&first.stdout) {
        let explained = project.tx0(&["explain", &id]);
        assert_eq!(explained.code, Some(0), "{explained:?}");
    }
    let again = timed(&["check", "--format", "agent"]);
    assert_eq!(again.stdout, first.stdout);
    assert!(steps(&again).contains(&"load report"), "{}", again.stderr);
}

/// Unchanged trees reuse their report, ids find their file through the last run, and named
/// files are checked without walking the tree; every answer is the one a full check gives.
#[test]
fn interactive_answers_look_only_at_what_they_need() {
    let project = Project::new();
    for i in 0..6 {
        project.write(&format!("d{}/f{i}.go", i % 2), GO_BAD);
    }
    project.write("p.py", PY_BAD);
    let timed = |args: &[&str]| project.tx0(&[args, &["--timings"]].concat());
    let elsewhere = |args: &[&str]| {
        Run::from(project.command().args(args).env("TX0_CACHE", project.outside("other")).output().unwrap())
    };

    for format in ["agent", "human", "json"] {
        let runs: Vec<Run> = (0..3).map(|_| timed(&["check", "--format", format])).collect();
        assert!(runs.iter().all(|r| r.stdout == runs[0].stdout && r.code == Some(1)), "{format}: {runs:?}");
        assert!(steps(&runs[2]).contains(&"load report"), "{format}: {}", runs[2].stderr);
        assert!(!steps(&runs[2]).contains(&"check"), "{format}: {}", runs[2].stderr);
    }
    project.write("tx0.toml", "tier = \"strict\"\n");
    let strict = timed(&["check", "--format", "agent"]);
    assert!(steps(&strict).contains(&"check"), "{}", strict.stderr);
    assert_eq!(strict.stdout, elsewhere(&["check", "--format", "agent"]).stdout);
    project.write("d0/f0.go", GO_GOOD);
    let edited = timed(&["check", "--format", "agent"]);
    assert!(steps(&edited).contains(&"check"), "{}", edited.stderr);
    assert_eq!(edited.stdout, elsewhere(&["check", "--format", "agent"]).stdout);

    let file = timed(&["check", "d1/f1.go", "--format", "agent"]);
    assert!(!steps(&file).contains(&"refresh"), "{}", file.stderr);
    assert_eq!(file.stdout, elsewhere(&["check", "d1/f1.go", "--format", "agent"]).stdout);

    // After a check of one file, ids of other files are still found through the record.
    let all = project.tx0(&["check", "--format", "agent"]).stdout;
    project.tx0(&["check", "d0/f0.go"]);
    for id in ids(&all) {
        let explained = timed(&["explain", &id]);
        assert_eq!(explained.code, Some(0), "{explained:?}");
        assert!(steps(&explained).contains(&"find ids"), "{}", explained.stderr);
        assert!(!steps(&explained).contains(&"refresh"), "{}", explained.stderr);
        assert_eq!(explained.stdout, elsewhere(&["explain", &id]).stdout);
        let fix = timed(&["fix", "--finding", &id, "--dry-run", "--diff"]);
        assert!(!steps(&fix).contains(&"refresh"), "{}", fix.stderr);
        assert_eq!(fix.stdout, elsewhere(&["fix", "--finding", &id, "--dry-run", "--diff"]).stdout);
    }
    let unknown = timed(&["explain", "abcdef12"]);
    assert_eq!(unknown.code, Some(2), "{unknown:?}");
    assert!(steps(&unknown).contains(&"refresh"), "an unknown id is looked for everywhere");

    let id = ids(&all).pop().unwrap();
    let suppressed = timed(&["suppress", &id, "--reason", "intended"]);
    assert_eq!(suppressed.code, Some(0), "{suppressed:?}");
    assert!(!steps(&suppressed).contains(&"refresh"), "{}", suppressed.stderr);
}

#[cfg(unix)]
#[test]
fn commands_work_without_a_writable_cache() {
    use std::os::unix::fs::PermissionsExt;
    let project = Project::new();
    project.write("main.go", GO_BAD);
    let git = have_git() && project.git(&["init", "-q"]);
    // A sandbox lets the agent write the workspace and the temporary directory only.
    let cache = project.cache();
    std::fs::create_dir_all(&cache).unwrap();
    std::fs::set_permissions(&cache, std::fs::Permissions::from_mode(0o555)).unwrap();
    let temp = project.outside("tmp");
    std::fs::create_dir_all(&temp).unwrap();
    let run =
        |args: &[&str]| -> Run { project.command().env("TMPDIR", &temp).args(args).output().unwrap().into() };
    let check = run(&["check", "--format", "agent"]);
    let hook = run(&["hook", "main.go"]);
    std::fs::set_permissions(&cache, std::fs::Permissions::from_mode(0o755)).unwrap();
    assert_eq!(check.code, Some(1), "{check:?}");
    assert!(check.stdout.starts_with("tx0: 1 finding"), "{check:?}");
    if git {
        assert_eq!(hook.code, Some(2), "{hook:?}");
    }
    assert!(std::fs::read_dir(&temp).unwrap().next().is_some(), "the state moved to the temporary directory");
}

#[test]
fn minified_scripts_are_skipped_with_a_note() {
    let project = Project::new();
    // A minified script with what would be findings, and one written by hand.
    let packed = format!(
        "!function(e){{{}}}(window);\n",
        "var a=e.b||{};eval(a.c);a.d=function(x){return x==x};".repeat(80)
    );
    project.write("static/loader.js", &packed);
    project.write("src/app.js", "function f(x) {\n  return x === x;\n}\nf(1);\n");
    let all = project.tx0(&["check", "--tier", "all", "--format", "agent"]);
    assert!(
        !all.stdout.contains("static/loader.js:") && !all.stdout.contains("\nstatic/loader.js\n"),
        "{}",
        all.stdout
    );
    assert!(
        all.stdout
            .contains("note: static/loader.js is minified (long lines with little whitespace), skipped"),
        "{}",
        all.stdout
    );
    let json = project.tx0(&["check", "--tier", "all", "--format", "json"]);
    assert!(json.stdout.contains("\"path\":\"static/loader.js\""), "{}", json.stdout);
    let named = project.tx0(&["check", "static/loader.js"]);
    assert!(
        named.stderr.contains("loader.js is minified (long lines with little whitespace), skipped"),
        "{named:?}"
    );

    // Many of them are counted on one line, unless named.
    for i in 0..5 {
        project.write(&format!("static/b{i}.js"), &packed);
    }
    let many = project.tx0(&["check", "--format", "agent"]);
    assert!(
        many.stdout.contains(
            "note: 6 minified files (long lines with little whitespace) skipped, such as static/b0.js"
        ),
        "{}",
        many.stdout
    );
    assert!(!many.stdout.contains("static/b1.js is minified"), "{}", many.stdout);
}

/// A Flask handler whose input is run as code, and a helper that runs code from its
/// parameter, which no input reaches.
const FLASK_EVAL: &str = "from flask import Flask, request\n\napp = Flask(__name__)\n\n\n@app.route(\"/calc\")\ndef calc():\n    expr = request.args.get(\"expr\")\n    return str(eval(expr))\n\n\ndef compute(expression):\n    return eval(expression)\n";

/// The rules that follow input, as the hook runs them when asked to.
const DEEP: &[&str] = &["--use", "security:recommended:deep"];

#[test]
fn a_flow_and_a_pattern_on_the_same_sink_are_one_finding() {
    let project = Project::new();
    project.write("app.py", FLASK_EVAL);
    let run = project.tx0(&[&["check", "--format", "json", "--max-findings", "0"], DEEP].concat());
    let rules: Vec<(String, u64)> = run
        .stdout
        .lines()
        .map(|line| {
            let finding = json(line);
            (str_at(&finding, "rule").to_owned(), u64_at(&finding, "range.start_line"))
        })
        .collect();
    assert!(rules.contains(&("tx0/python:request-value-evaluated".to_owned(), 9)), "{rules:?}");
    assert!(
        !rules.contains(&("tx0/python:eval-exec".to_owned(), 9)),
        "the flow from the request says more than the pattern on the same call: {rules:?}"
    );
    assert!(
        rules.contains(&("tx0/python:eval-exec".to_owned(), 13)),
        "a pattern with no flow on its sink stays: {rules:?}"
    );
    let again = project.tx0(&[&["check", "--format", "json", "--max-findings", "0"], DEEP].concat());
    assert_eq!(again.stdout, run.stdout, "the same from the cache");
}

#[test]
fn findings_that_follow_values_are_not_new_after_an_edit_elsewhere() {
    if !have_git() {
        return;
    }
    let project = Project::new();
    project.write("app.py", FLASK_EVAL);
    committed(&project);
    // Lines added above move the finding; it is the one that was committed.
    project.write("app.py", format!("import os\nimport sys\n# edited\n{FLASK_EVAL}"));
    let hook = project.tx0(&[&["hook", "--block", "low"], DEEP, &["app.py"]].concat());
    assert_eq!(hook.code, Some(0), "{hook:?}");
    assert!(hook.stdout.is_empty() && hook.stderr.is_empty(), "{hook:?}");
    let changed = project.tx0(&[&["check", "--format", "agent", "--changed"], DEEP].concat());
    assert_eq!(changed.code, Some(0), "{changed:?}");
    assert!(!changed.stdout.contains("request-value-evaluated"), "{}", changed.stdout);

    // With a session, the note before the edit is the base.
    let payload = format!(
        r#"{{"session_id":"s","cwd":"{}","hook_event_name":"PostToolUse","tool_name":"Edit","tool_input":{{"file_path":"app.py","old_string":"a","new_string":"b"}}}}"#,
        project.root().display().to_string().replace('\\', "\\\\")
    );
    let before = project.tx0_with_input(&[&["hook", "--before"], DEEP].concat(), payload.as_bytes());
    assert_eq!(before.code, Some(0), "{before:?}");
    project.write("app.py", format!("import os\nimport sys\n# edited again\n{FLASK_EVAL}"));
    let after = project.tx0_with_input(&[&["hook", "--block", "low"], DEEP].concat(), payload.as_bytes());
    assert_eq!(after.code, Some(0), "{after:?}");
    assert!(after.stdout.is_empty() && after.stderr.is_empty(), "{after:?}");

    // A new flow is new.
    project.write(
        "app.py",
        FLASK_EVAL.replace(
            "def compute(expression):",
            "@app.route(\"/compute\")\ndef compute():\n    expression = request.args[\"e\"]",
        ),
    );
    let new = project.tx0_with_input(&[&["hook", "--block", "low"], DEEP].concat(), payload.as_bytes());
    assert_eq!(new.code, Some(2), "{new:?}");
    assert!(new.stderr.contains("1 new problem"), "{}", new.stderr);
    assert!(new.stderr.contains("tx0/python:request-value-evaluated"), "{}", new.stderr);
}

/// The rules of the findings a report of the agent format lists, in order.
fn listed_rules(text: &str) -> Vec<String> {
    text.lines()
        .filter(|line| line.starts_with("  ") && !line.starts_with("   "))
        .filter_map(|line| line.split_whitespace().find(|w| w.starts_with("tx0/")).map(str::to_owned))
        .collect()
}

#[test]
fn the_checks_of_an_agent_show_the_same_security_hints_and_tx0_check_does_not() {
    if !have_git() {
        return;
    }
    let project = Project::new();
    project.write("app.py", "from flask import Flask\n\napp = Flask(__name__)\n");
    committed(&project);
    project.write("app.py", FLASK_EVAL);

    let hook = project.tx0(&["hook", "app.py"]);
    assert_eq!(hook.code, Some(0), "hints do not block: {hook:?}");
    let from_hook = listed_rules(&hook.stdout);
    assert!(from_hook.contains(&"tx0/python:request-value-evaluated".to_owned()), "{}", hook.stdout);
    assert!(hook.stdout.contains("hints"), "{}", hook.stdout);

    let call = r#"{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"check_changed","arguments":{"since":"HEAD"}}}"#;
    let mcp = project.tx0_with_input(&["mcp"], format!("{call}\n").as_bytes());
    let reply = json(mcp.stdout.lines().next().unwrap());
    let text = str_at(&array_at(&reply, "result.content")[0], "text").to_owned();
    assert_eq!(listed_rules(&text), from_hook, "check_changed: {text}\nhook: {}", hook.stdout);

    // `--hints` asks for them; the format alone does not change which findings come.
    let changed = project.tx0(&["check", "--changed", "--hints", "--format", "agent"]);
    for rule in &from_hook {
        assert!(changed.stdout.contains(rule.as_str()), "{rule}: {}", changed.stdout);
    }
    let plain = project.tx0(&["check", "--changed", "--format", "agent"]);
    assert!(!plain.stdout.contains("request-value-evaluated"), "{}", plain.stdout);

    let check = project.tx0(&["check", "--format", "agent"]);
    assert!(
        !check.stdout.contains("request-value-evaluated") && !check.stdout.contains("eval-exec"),
        "a check of the tree runs the configured tier only: {}",
        check.stdout
    );

    project.write("tx0.toml", "[hook]\nsecurity-hints = false\n");
    let off = project.tx0(&["hook", "app.py"]);
    assert_eq!(off.code, Some(0), "{off:?}");
    assert!(!off.stdout.contains("request-value-evaluated"), "{}", off.stdout);
    project.write("tx0.toml", "profile = \"ci\"\n");
    let profile = project.tx0(&["hook", "app.py"]);
    assert!(profile.stdout.contains("request-value-evaluated"), "ci runs it by itself: {}", profile.stdout);
}

#[test]
fn templated_yaml_files_are_named_as_not_checked() {
    let project = Project::new();
    let manifest = "apiVersion: v1\nkind: Pod\nmetadata:\n  name: {{ .Release.Name }}\nspec:\n  hostNetwork: true\n  containers: [{name: a, image: a:1}]\n";
    project.write("charts/a/templates/pod.yaml", manifest);
    let agent = project.tx0(&["check", "--tier", "all", "--format", "agent"]);
    assert!(
        agent.stdout.contains(
            "note: charts/a/templates/pod.yaml is a templated YAML file (Helm, Go or Jinja templates); the kubernetes rules and the other rules that read its structure did not check it\n"
        ),
        "{}",
        agent.stdout
    );
    assert!(!agent.stdout.contains("has syntax errors"), "{}", agent.stdout);
    let json = project.tx0(&["check", "--tier", "all", "--format", "json"]);
    assert!(json.stdout.contains("\"path\":\"charts/a/templates/pod.yaml\""), "{}", json.stdout);
    for i in 0..4 {
        project.write(&format!("charts/a/templates/p{i}.yaml"), manifest);
    }
    let many = project.tx0(&["check", "--format", "agent"]);
    assert!(
        many.stdout.contains(
            "note: 5 templated YAML files (Helm, Go or Jinja templates) were not checked by the kubernetes rules"
        ),
        "{}",
        many.stdout
    );
    let named = project.tx0(&["check", "--format", "agent", "charts/a/templates/p0.yaml"]);
    assert!(named.stdout.contains("p0.yaml is a templated YAML file"), "{}", named.stdout);

    // The hook says so once per session.
    let payload = format!(
        r#"{{"session_id":"t","cwd":{},"hook_event_name":"PostToolUse","tool_name":"Write","tool_input":{{"file_path":"charts/a/templates/pod.yaml"}}}}"#,
        tx0_json::Value::String(project.root().display().to_string()).to_json()
    );
    let hook = project.tx0_with_input(&["hook"], payload.as_bytes());
    assert_eq!(hook.code, Some(0), "{hook:?}");
    assert!(hook.stdout.contains("pod.yaml is a templated YAML file"), "{hook:?}");
    let again = project.tx0_with_input(&["hook"], payload.as_bytes());
    assert!(!again.stdout.contains("templated"), "{again:?}");
}

/// A Django or Hugo template that makes XML is no XML document: the hook does not block on
/// it, and the note names it as a template (devsim r25-ED).
#[test]
fn xml_templates_are_named_as_not_checked() {
    let project = Project::new();
    project.write(
        "templates/feed.xml",
        "{% load i18n %}<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<feed>{{ title }}</feed>\n",
    );
    let agent = project.tx0(&["check", "--format", "agent"]);
    assert_eq!(agent.code, Some(0), "{agent:?}");
    assert!(!agent.stdout.contains("tx0/xml:"), "{}", agent.stdout);
    assert!(
        agent.stdout.contains(
            "note: templates/feed.xml is a template (Django, Jinja, Go or ERB tags); the rules that read its structure did not check it\n"
        ),
        "{}",
        agent.stdout
    );
}

#[test]
fn the_ids_of_security_hints_work_with_explain_fix_and_suppress() {
    if !have_git() {
        return;
    }
    let project = Project::new();
    project.write("app.py", "from flask import Flask\n\napp = Flask(__name__)\n");
    committed(&project);
    project.write("app.py", FLASK_EVAL);
    let hook = project.tx0(&["hook", "app.py"]);
    assert_eq!(hook.code, Some(0), "{hook:?}");
    let line = hook
        .stdout
        .lines()
        .find(|l| l.contains("tx0/python:request-value-evaluated"))
        .unwrap_or_else(|| panic!("{}", hook.stdout));
    let id = line.split_whitespace().next().unwrap().to_owned();

    let explain = project.tx0(&["explain", &id]);
    assert_eq!(explain.code, Some(0), "{explain:?}");
    assert!(explain.stdout.contains("tx0/python:request-value-evaluated"), "{}", explain.stdout);

    let fix = project.tx0(&["fix", "--finding", &id]);
    assert!(
        !fix.stderr.contains("no current finding") && !fix.stdout.contains("no current finding"),
        "{fix:?}"
    );
    assert!(format!("{}{}", fix.stdout, fix.stderr).contains("no fix"), "{fix:?}");

    let suppress = project.tx0(&["suppress", &id, "--reason", "only administrators reach this route"]);
    assert_eq!(suppress.code, Some(0), "{suppress:?}");
    assert!(suppress.stdout.starts_with(&format!("suppressed {id} at app.py:")), "{}", suppress.stdout);
    let after = project.tx0(&["hook", "app.py"]);
    assert!(!after.stdout.contains("request-value-evaluated"), "{}", after.stdout);
    assert!(!after.stdout.contains("matches no finding"), "{}", after.stdout);
}

#[test]
fn the_ids_of_hints_from_check_changed_work_with_explain_fix_and_suppress() {
    if !have_git() {
        return;
    }
    let project = Project::new();
    project.write("app.py", "from flask import Flask\n\napp = Flask(__name__)\n");
    committed(&project);
    project.write("app.py", FLASK_EVAL);
    let changed = project.tx0(&["check", "--changed", "--hints", "--format", "agent"]);
    let line = changed
        .stdout
        .lines()
        .find(|l| l.contains("tx0/python:request-value-evaluated"))
        .unwrap_or_else(|| panic!("{changed:?}"));
    let id = line.split_whitespace().next().unwrap().to_owned();

    let explain = project.tx0(&["explain", &id]);
    assert_eq!(explain.code, Some(0), "{explain:?}");
    assert!(explain.stdout.contains("tx0/python:request-value-evaluated"), "{}", explain.stdout);
    let fix = project.tx0(&["fix", "--finding", &id]);
    assert!(format!("{}{}", fix.stdout, fix.stderr).contains("no fix"), "{fix:?}");
    let suppress = project.tx0(&["suppress", &id, "--reason", "only administrators reach this route"]);
    assert_eq!(suppress.code, Some(0), "{suppress:?}");
    let after = project.tx0(&["check", "--changed", "--hints", "--format", "agent"]);
    assert!(!after.stdout.contains("request-value-evaluated"), "{}", after.stdout);
}

#[test]
fn the_ids_of_hints_from_check_changed_in_c_work_with_explain_and_suppress() {
    if !have_git() {
        return;
    }
    let project = Project::new();
    project.write(
        "log.c",
        "#include <stdio.h>\n\nvoid show(const char *value) {\n    printf(\"%s\\n\", value);\n}\n",
    );
    committed(&project);
    project.write("log.c", "#include <stdio.h>\n\nvoid show(const char *value) {\n    printf(value);\n}\n");
    let changed = project.tx0(&["check", "--changed", "--hints", "--format", "agent"]);
    let line = changed
        .stdout
        .lines()
        .find(|l| l.starts_with("  ") && l.contains("tx0/c:"))
        .unwrap_or_else(|| panic!("{changed:?}"));
    let id = line.split_whitespace().next().unwrap().to_owned();
    let explain = project.tx0(&["explain", &id]);
    assert_eq!(explain.code, Some(0), "{explain:?}\n{}", changed.stdout);
    let suppress = project.tx0(&["suppress", &id, "--reason", "the value is a constant format"]);
    assert_eq!(suppress.code, Some(0), "{suppress:?}");
}

#[test]
fn narrow_strict_security_rules_come_as_hints_in_the_checks_of_an_agent() {
    if !have_git() {
        return;
    }
    let project = Project::new();
    project.write("tokens.py", "import jwt\n");
    project.write("buf.c", "#include <stdlib.h>\n#include <string.h>\n");
    committed(&project);
    project.write(
        "tokens.py",
        "import jwt\n\n\ndef read(token, key):\n    return jwt.decode(token, key, algorithms=[\"none\", \"HS256\"])\n",
    );
    project.write(
        "buf.c",
        "#include <stdlib.h>\n#include <string.h>\n\nvoid f(void) {\n    int a[8];\n    for (int i = 0; i <= 8; i++) {\n        a[i] = 0;\n    }\n}\n",
    );
    let rules = ["tx0/python:jwt-none-algorithm", "tx0/c:loop-past-array-end"];
    let hook = project.tx0(&["hook", "tokens.py", "buf.c"]);
    assert_eq!(hook.code, Some(0), "hints do not block: {hook:?}");
    let changed = project.tx0(&["check", "--changed", "--hints", "--format", "agent"]);
    let call = r#"{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"check_changed","arguments":{"since":"HEAD"}}}"#;
    let mcp = project.tx0_with_input(&["mcp"], format!("{call}\n").as_bytes());
    for rule in rules {
        assert!(hook.stdout.contains(rule), "hook, {rule}: {}", hook.stdout);
        assert!(changed.stdout.contains(rule), "check --changed --hints, {rule}: {}", changed.stdout);
        assert!(mcp.stdout.contains(rule), "check_changed, {rule}: {}", mcp.stdout);
    }
    let check = project.tx0(&["check", "--format", "agent"]);
    for rule in rules {
        assert!(!check.stdout.contains(rule), "tx0 check runs the configured tier: {}", check.stdout);
    }
    project.write("tx0.toml", "[hook]\nsecurity-hints = false\n");
    let off = project.tx0(&["hook", "tokens.py", "buf.c"]);
    assert!(!off.stdout.contains("jwt-none-algorithm"), "{}", off.stdout);
    project.write("tx0.toml", "[rules]\n\"tx0/c:loop-past-array-end\" = \"off\"\n");
    let own = project.tx0(&["hook", "tokens.py", "buf.c"]);
    assert!(
        !own.stdout.contains("loop-past-array-end") && own.stdout.contains("jwt-none-algorithm"),
        "{}",
        own.stdout
    );
}

/// The open-redirect pack stays out of the hints, but its PHP rule that reads the target
/// straight from the request is precise enough to show.
#[test]
fn php_redirects_from_the_request_come_as_hints() {
    if !have_git() {
        return;
    }
    let project = Project::new();
    project.write("go.php", "<?php\n");
    committed(&project);
    project.write(
        "go.php",
        "<?php\nfunction go() {\n    header(\"Location: \" . $_GET[\"next\"]);\n    exit;\n}\n",
    );
    let hook = project.tx0(&["hook", "go.php"]);
    assert_eq!(hook.code, Some(0), "hints do not block: {hook:?}");
    assert!(hook.stdout.contains("tx0/php:redirect-from-request"), "{}", hook.stdout);
    let changed = project.tx0(&["check", "--changed", "--hints", "--format", "agent"]);
    assert!(changed.stdout.contains("tx0/php:redirect-from-request"), "{}", changed.stdout);
}

/// Two reliability rules of tier recommended that were right on real code come as hints in
/// the checks of an agent: a dropped promise and a rows loop without `rows.Err()`.
#[test]
fn dropped_promises_and_unchecked_rows_come_as_hints() {
    if !have_git() {
        return;
    }
    let project = Project::new();
    project.write("save.ts", "export {};\n");
    project.write("go.mod", "module m\n\ngo 1.22\n");
    project.write("names.go", "package m\n");
    committed(&project);
    project.write(
        "save.ts",
        "async function save(item: string) {\n  return item;\n}\n\
         export async function run(item: string) {\n  save(item);\n}\n",
    );
    project.write(
        "names.go",
        "package m\n\nimport \"database/sql\"\n\n\
         func Names(db *sql.DB) ([]string, error) {\n\
         \trows, err := db.Query(\"SELECT name FROM users\")\n\
         \tif err != nil {\n\t\treturn nil, err\n\t}\n\
         \tdefer rows.Close()\n\
         \tvar out []string\n\
         \tfor rows.Next() {\n\t\tvar name string\n\t\t_ = rows.Scan(&name)\n\t\tout = append(out, name)\n\t}\n\
         \treturn out, nil\n}\n",
    );
    let hook = project.tx0(&["hook", "save.ts", "names.go"]);
    assert_eq!(hook.code, Some(0), "hints do not block: {hook:?}");
    for rule in ["tx0/ts:unawaited-async-call", "tx0/go:rows-error-unchecked"] {
        assert!(hook.stdout.contains(rule), "{rule}: {}", hook.stdout);
    }
    let changed = project.tx0(&["check", "--changed", "--hints", "--format", "agent"]);
    assert!(changed.stdout.contains("tx0/go:rows-error-unchecked"), "{}", changed.stdout);
}

#[test]
fn the_ids_of_security_hints_in_rust_work_with_explain_and_suppress() {
    if !have_git() {
        return;
    }
    let project = Project::new();
    project.write("Cargo.toml", "[package]\nname = \"app\"\nversion = \"0.1.0\"\nedition = \"2021\"\n");
    project.write("src/main.rs", "fn main() {}\n");
    committed(&project);
    let handler = "use axum::extract::Path;\n\nasync fn user(Path(name): Path<String>, db: Db) -> String {\n    db.execute(&format!(\"DELETE FROM users WHERE name = '{name}'\")).await;\n    name\n}\n\nfn main() {}\n";
    project.write("src/main.rs", handler);
    let hook = project.tx0(&["hook", "src/main.rs"]);
    assert_eq!(hook.code, Some(0), "{hook:?}");
    let line = hook
        .stdout
        .lines()
        .find(|l| l.contains("tx0/rust:sql-built-with-format"))
        .unwrap_or_else(|| panic!("{}", hook.stdout));
    let id = line.split_whitespace().next().unwrap().to_owned();
    let explain = project.tx0(&["explain", &id]);
    assert_eq!(explain.code, Some(0), "{explain:?}");
    let suppress = project.tx0(&["suppress", &id, "--reason", "names are checked against the user table"]);
    assert_eq!(suppress.code, Some(0), "{suppress:?}");
    let after = project.tx0(&["hook", "src/main.rs"]);
    assert!(!after.stdout.contains("sql-built-with-format"), "{}", after.stdout);
}
