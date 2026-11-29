//! Measures the project index on a tree given by `TX0_PROJECT_BENCH`: the time to summarize
//! its files and to build the view, the memory of both, and what one edit costs. Run with
//! `cargo test --release -p tx0-check --test project_bench -- --ignored --nocapture`.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Instant;

use tx0_project::{Family, Project, ProjectFile, Summary};
use tx0_rule::LanguagePack;

fn files(root: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(root) else { return };
    let mut entries: Vec<_> = entries.filter_map(Result::ok).collect();
    entries.sort_by_key(std::fs::DirEntry::path);
    for entry in entries {
        let path = entry.path();
        if path.is_dir() {
            if path.file_name().is_some_and(|n| n != ".git" && n != "node_modules") {
                files(&path, out);
            }
        } else {
            out.push(path);
        }
    }
}

/// Prints the summary of the file `TX0_SUMMARY_DUMP`, for looking into a finding.
#[test]
#[ignore = "a look at a file outside the repository"]
fn dump_summary() {
    let Some(path) = std::env::var_os("TX0_SUMMARY_DUMP").map(PathBuf::from) else { return };
    let text = std::fs::read_to_string(&path).expect("a readable file");
    let rel = path.to_string_lossy().replace('\\', "/");
    let pack = tx0_java_rules::pack_with(Vec::new());
    let ts = tx0_ts_rules::packs();
    let pack = if pack.handles(&rel) { &pack } else { ts.iter().find(|p| p.handles(&rel)).expect("a pack") };
    let s = tx0_rule::summarize(pack, &rel, &text, true).expect("a summary");
    println!("module {:?} flags {:#x}", s.str(s.module), s.flags);
    for (i, t) in s.types.iter().enumerate() {
        let supers: Vec<&str> = s.supers_of(t).iter().map(|x| s.str(x.name)).collect();
        println!(
            "type {i} {} outer {} {:?} flags {:#x} supers {supers:?}",
            s.str(t.name),
            t.outer,
            t.kind,
            t.flags
        );
        for m in s.members_of(t) {
            let params: Vec<&str> = s.params_of(m).iter().map(|p| s.str(*p)).collect();
            println!("  {:?} {} {params:?} flags {:#x}", m.kind, s.str(m.name), m.flags);
        }
    }
    for i in &s.imports {
        println!("import {} {} {} {:#x}", s.str(i.module), s.str(i.name), s.str(i.local), i.flags);
    }
    for e in &s.exports {
        println!("export {} {} {} {:?}", s.str(e.name), s.str(e.local), s.str(e.from), e.kind);
    }
    for r in &s.refs {
        println!("ref {:?} ctx {} {} {} {}", r.kind, r.ctx, s.str(r.owner), s.str(r.name), r.arity);
    }
}

#[test]
#[ignore = "a measurement on a tree outside the repository"]
fn project_index() {
    let Some(root) = std::env::var_os("TX0_PROJECT_BENCH").map(PathBuf::from) else { return };
    let mut packs: Vec<LanguagePack> = vec![tx0_java_rules::pack_with(Vec::new())];
    packs.extend(
        [tx0_ts::Dialect::JAVASCRIPT, tx0_ts::Dialect::TYPESCRIPT, tx0_ts::Dialect::TSX]
            .map(|d| tx0_ts_rules::pack_with(d, Vec::new())),
    );
    let mut all = Vec::new();
    files(&root, &mut all);
    let mut parse = 0.0;
    let mut summarize = 0.0;
    let mut scopes = 0.0;
    let mut summaries: Vec<ProjectFile> = Vec::new();
    for path in &all {
        let rel = path.strip_prefix(&root).unwrap_or(path).to_string_lossy().replace('\\', "/");
        let Some(pack) = packs.iter().find(|p| p.handles(&rel)) else { continue };
        let Ok(text) = std::fs::read_to_string(path) else { continue };
        if (pack.generated)(&text) {
            continue;
        }
        let start = Instant::now();
        let tree = (pack.parse)(text.as_bytes());
        parse += start.elapsed().as_secs_f64();
        if std::path::Path::new(&rel).extension().is_some_and(|e| e == "java") {
            let start = Instant::now();
            let _ = tx0_java_rules::scope::Scopes::new(&tree);
            scopes += start.elapsed().as_secs_f64();
        }
        let start = Instant::now();
        // Parses again: what is measured is the difference.
        let Some(summary) = tx0_rule::summarize(pack, &rel, &text, true) else { continue };
        summarize += start.elapsed().as_secs_f64();
        summaries.push(ProjectFile { path: rel.into(), summary: Arc::new(summary) });
    }
    let n = summaries.len();
    println!("files: {n}");
    println!(
        "parse: {:.0} ms, name resolution: {:.0} ms, parse and summarize (with name resolution): {:.0} ms",
        parse * 1e3,
        scopes * 1e3,
        summarize * 1e3
    );
    let mut parts = [0usize; 6];
    let mut names = [""; 6];
    let mut encoded = 0;
    for f in &summaries {
        for (i, (name, bytes)) in f.summary.heap_parts().into_iter().enumerate() {
            parts[i] += bytes;
            names[i] = name;
        }
        encoded += f.summary.encode().len();
    }
    let total: usize = parts.iter().sum();
    println!("summaries: {} KiB in memory, {} KiB encoded", total / 1024, encoded / 1024);
    for (name, bytes) in names.iter().zip(parts) {
        println!("  {name}: {} KiB", bytes / 1024);
    }
    let start = Instant::now();
    let decoded: Vec<Summary> =
        summaries.iter().filter_map(|f| Summary::decode(&f.summary.encode())).collect();
    println!(
        "encode and decode all: {:.0} ms ({} decoded)",
        start.elapsed().as_secs_f64() * 1e3,
        decoded.len()
    );
    for family in [Family::Java, Family::Ecma] {
        let members: Vec<ProjectFile> =
            summaries.iter().filter(|f| f.summary.family == family).cloned().collect();
        if members.is_empty() {
            continue;
        }
        let count = members.len();
        let start = Instant::now();
        let project = Project::new(family, members);
        println!(
            "{family:?} view: {count} files, {} types, built in {:.0} ms, {} KiB besides the summaries",
            project.type_count(),
            start.elapsed().as_secs_f64() * 1e3,
            project.heap_size() / 1024
        );
    }
}
