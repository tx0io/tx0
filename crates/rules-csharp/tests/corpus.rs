//! Every rule on real code, on request: the files of the directories in
//! `TX0_CSHARP_CORPUS`, separated by `:`, are checked with all rules, and each finding is
//! printed as a line of JSON with its path relative to the root, line, rule and message.
//! This is the run used to measure the precision of the rules.
//!
//! ```text
//! TX0_CSHARP_CORPUS=~/src/roslyn cargo test --test corpus -- --ignored --nocapture
//! ```

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::thread;

use tx0_config::{Effective, Level};
use tx0_csharp_rules::{pack_with, rules};
use tx0_diagnostics::LineIndex;
use tx0_rule::analyze;

fn sources(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else { return };
    let mut entries: Vec<_> = entries.filter_map(Result::ok).map(|entry| entry.path()).collect();
    entries.sort();
    for path in entries {
        if path.is_dir() {
            sources(&path, out);
        } else if path.extension().is_some_and(|extension| extension == "cs") {
            out.push(path);
        }
    }
}

fn quote(text: &str) -> String {
    let mut out = String::from("\"");
    for c in text.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            c if (c as u32) < 0x20 => out.push(' '),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

#[test]
#[ignore = "needs TX0_CSHARP_CORPUS"]
fn corpus() {
    let roots = std::env::var("TX0_CSHARP_CORPUS").expect("TX0_CSHARP_CORPUS names directories");
    let all = rules();
    let effective: Vec<Effective> = all
        .iter()
        .map(|rule| {
            let info = rule.info();
            Effective {
                rule: info.id.clone(),
                level: Level::Warning,
                params: info.params.iter().map(|p| (p.name.clone(), p.default.clone())).collect(),
                because: Vec::new(),
            }
        })
        .collect();
    let pairs: Vec<(&dyn tx0_rule::Rule, &Effective)> =
        all.iter().map(AsRef::as_ref).zip(&effective).collect();
    let pack = pack_with(Vec::new());
    for root in roots.split(':').filter(|root| !root.is_empty()) {
        let mut paths = Vec::new();
        sources(Path::new(root), &mut paths);
        let paths: Vec<PathBuf> = paths
            .into_iter()
            .filter(|p| pack.handles(&p.strip_prefix(root).unwrap_or(p).to_string_lossy()))
            .collect();
        let next = Mutex::new(0usize);
        let lines = Mutex::new(Vec::new());
        thread::scope(|scope| {
            for _ in 0..thread::available_parallelism().map_or(1, usize::from) {
                scope.spawn(|| {
                    loop {
                        let index = {
                            let mut next = next.lock().unwrap();
                            *next += 1;
                            *next - 1
                        };
                        let Some(path) = paths.get(index) else { break };
                        let Ok(text) = fs::read_to_string(path) else { continue };
                        let relative = path.strip_prefix(root).unwrap_or(path).to_string_lossy().into_owned();
                        let analysis = analyze(&pack, &pairs, &relative, &text);
                        let index = LineIndex::new(&text);
                        let mut out = Vec::new();
                        for finding in analysis.findings {
                            let line = index.position(&text, finding.span.start).line + 1;
                            out.push((
                                relative.clone(),
                                line,
                                format!(
                                    "{{\"rule\":{},\"path\":{},\"message\":{},\"range\":{{\"start_line\":{line}}}}}",
                                    quote(&finding.rule),
                                    quote(&relative),
                                    quote(&finding.message)
                                ),
                            ));
                        }
                        lines.lock().unwrap().extend(out);
                    }
                });
            }
        });
        let mut lines = lines.into_inner().unwrap();
        lines.sort();
        for (_, _, line) in lines {
            println!("{line}");
        }
    }
}
