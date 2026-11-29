//! The findings of the default and recommended C rules on a real tree, once with the
//! headers of this machine and once with only the headers that come with tx0.
//!
//! ```text
//! TX0_C_SLICE=/path/to/tree cargo test -p tx0-c-rules --test slice -- --ignored --nocapture
//! ```
//!
//! The tree needs a `compile_flags.txt` or `compile_commands.json`. The test prints how
//! many files each way preprocessed as units and every finding that only one way gives,
//! and fails if there is any.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use tx0_config::{Effective, Level, Tier};
use tx0_rule::{Environment, analyze_with_view};

fn sources(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    let mut entries: Vec<_> = entries.filter_map(Result::ok).map(|e| e.path()).collect();
    entries.sort();
    for path in entries {
        if path.is_dir() {
            sources(&path, out);
        } else if path.extension().is_some_and(|e| e == "c") {
            out.push(path);
        }
    }
}

/// The findings on every source file, and how many files were viewed as units.
fn findings(root: &Path, files: &[PathBuf], environment: &dyn Environment) -> (BTreeSet<String>, usize) {
    let rules: Vec<_> = tx0_c_rules::rules()
        .into_iter()
        .filter(|r| matches!(r.info().tier, Tier::Default | Tier::Recommended))
        .collect();
    let effective: Vec<Effective> = rules
        .iter()
        .map(|r| {
            let info = r.info();
            Effective {
                rule: info.id.clone(),
                level: Level::Warning,
                params: info.params.iter().map(|p| (p.name.clone(), p.default.clone())).collect(),
                because: Vec::new(),
            }
        })
        .collect();
    let pairs: Vec<_> = rules.iter().map(Box::as_ref).zip(&effective).collect();
    let pack = tx0_c_rules::pack_with(Vec::new());
    let mut found = BTreeSet::new();
    let mut units = 0;
    for file in files {
        let Ok(text) = std::fs::read_to_string(file) else { continue };
        let path = file.strip_prefix(root).expect("inside").to_string_lossy().replace('\\', "/");
        let view = environment.covers(&path).then(|| environment.view(&path, &text)).flatten();
        units += usize::from(view.as_ref().is_some_and(tx0_c_rules::unit::is_unit));
        let analysis = analyze_with_view(&pack, &pairs, &path, &text, &[], view.as_ref());
        for (line, finding) in analysis.lines.iter().zip(&analysis.findings) {
            found.insert(format!("{path}:{}: {}: {}", line + 1, finding.rule, finding.message));
        }
    }
    (found, units)
}

#[test]
#[ignore = "needs a tree in TX0_C_SLICE"]
fn bundled_headers_give_the_findings_of_the_machine() {
    let root = PathBuf::from(std::env::var("TX0_C_SLICE").expect("TX0_C_SLICE names a tree"));
    let mut files = Vec::new();
    sources(&root, &mut files);
    let machine = std::env::temp_dir().join(format!("tx0-empty-machine-{}", std::process::id()));
    std::fs::create_dir_all(&machine).expect("create");
    let here = tx0_c_rules::environment(&root).expect("compile flags in the tree");
    let bundled = tx0_c_rules::environment_on(&root, &machine).expect("compile flags in the tree");
    let (with_machine, units_machine) = findings(&root, &files, here.as_ref());
    let (with_bundled, units_bundled) = findings(&root, &files, bundled.as_ref());
    println!(
        "{} files; units: {units_machine} with the machine's headers, {units_bundled} with the bundled ones; \
         findings: {} and {}",
        files.len(),
        with_machine.len(),
        with_bundled.len()
    );
    println!("notes: {:?}", bundled.notes());
    let only_machine: Vec<_> = with_machine.difference(&with_bundled).collect();
    let only_bundled: Vec<_> = with_bundled.difference(&with_machine).collect();
    for f in &only_machine {
        println!("only with the machine's headers: {f}");
    }
    for f in &only_bundled {
        println!("only with the bundled headers: {f}");
    }
    let _ = std::fs::remove_dir_all(&machine);
    assert!(only_machine.is_empty() && only_bundled.is_empty() && units_machine == units_bundled);
}
