//! Fetching the corpus: one tarball per project at its pinned commit, without history and
//! without binary files, or a hard-linked copy of a tree that is already on the machine.

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::thread;

use super::{Corpus, Options, Project, home};

/// A file in each fetched tree that holds the commit it was fetched at.
pub(crate) const MARKER: &str = ".tx0-calib";

/// File types that no language pack reads, left out of the tarballs to save space.
const BINARY: [&str; 62] = [
    "png",
    "jpg",
    "jpeg",
    "gif",
    "ico",
    "icns",
    "bmp",
    "tif",
    "tiff",
    "webp",
    "psd",
    "pdf",
    "zip",
    "gz",
    "tgz",
    "bz2",
    "xz",
    "7z",
    "rar",
    "jar",
    "war",
    "class",
    "so",
    "dylib",
    "dll",
    "exe",
    "a",
    "o",
    "obj",
    "lib",
    "bin",
    "dat",
    "mp3",
    "mp4",
    "wav",
    "ogg",
    "flac",
    "mov",
    "avi",
    "webm",
    "ttf",
    "otf",
    "woff",
    "woff2",
    "eot",
    "pyc",
    "wasm",
    "onnx",
    "pt",
    "safetensors",
    "h5",
    "pkl",
    "npy",
    "npz",
    "parquet",
    "sqlite",
    "db",
    "keystore",
    "glb",
    "fbx",
    "blend",
    "svg",
];

pub(crate) fn run(corpus: &Corpus, options: &Options) -> Vec<String> {
    let budget = options.budget_gb.unwrap_or(25) << 30;
    let wanted: Vec<&Project> = corpus.projects.iter().filter(|p| options.wants(&p.lang)).collect();
    let used = AtomicU64::new(downloaded_bytes(corpus));
    let next = AtomicUsize::new(0);
    let problems = Mutex::new(Vec::new());
    // Trees by commit, so that a project listed under two languages is linked, not fetched twice.
    let fetched: Mutex<BTreeMap<String, PathBuf>> = Mutex::new(BTreeMap::new());
    let jobs = options.jobs.unwrap_or(6);
    thread::scope(|scope| {
        for _ in 0..jobs {
            scope.spawn(|| {
                while let Some(project) = wanted.get(next.fetch_add(1, Ordering::Relaxed)) {
                    let tree = corpus.tree(project);
                    if tree.join(MARKER).is_file() {
                        continue;
                    }
                    if !project.source.starts_with("bench:") && used.load(Ordering::Relaxed) > budget {
                        problems
                            .lock()
                            .expect("lock")
                            .push(format!("{}: over the budget, not fetched", project.repo));
                        continue;
                    }
                    let same = fetched.lock().expect("lock").get(&project.commit).cloned();
                    match fetch(project, &tree, same.as_deref()) {
                        Ok(bytes) => {
                            used.fetch_add(bytes, Ordering::Relaxed);
                            if project.commit != "-" {
                                fetched.lock().expect("lock").insert(project.commit.clone(), tree.clone());
                            }
                            println!("fetched {} ({} MB)", project.key(), bytes >> 20);
                        }
                        Err(error) => {
                            problems.lock().expect("lock").push(format!("{}: {error}", project.repo));
                        }
                    }
                }
            });
        }
    });
    if let Err(error) = write_manifest(corpus) {
        problems.lock().expect("lock").push(error);
    }
    println!("downloaded: {} MB", downloaded_bytes(corpus) >> 20);
    problems.into_inner().expect("lock")
}

/// Fetches one project into `tree` and returns the bytes it added to the disk.
fn fetch(project: &Project, tree: &Path, same: Option<&Path>) -> Result<u64, String> {
    let partial = tree.with_extension("partial");
    let _ = fs::remove_dir_all(&partial);
    fs::create_dir_all(&partial).map_err(|e| format!("cannot create {}: {e}", partial.display()))?;
    let local = project.source.strip_prefix("bench:").map(|p| home().join(".cache/tx0-bench").join(p));
    let mut added = 0;
    if let Some(from) = local.as_deref().filter(|p| p.is_dir()).or(same.filter(|p| p.is_dir())) {
        link(from, &partial)?;
    } else {
        let commit = if project.commit == "-" { "HEAD" } else { project.commit.as_str() };
        download(&project.repo, commit, &partial)?;
        added = tree_size(&partial).0;
    }
    fs::write(partial.join(MARKER), format!("{}\n", project.commit)).map_err(|e| e.to_string())?;
    let _ = fs::remove_dir_all(tree);
    fs::rename(&partial, tree).map_err(|e| format!("cannot move into {}: {e}", tree.display()))?;
    Ok(added)
}

/// Copies a tree as hard links, which takes no space for the files.
fn link(from: &Path, to: &Path) -> Result<(), String> {
    let status = Command::new("cp")
        .arg("-al")
        .arg(format!("{}/.", from.display()))
        .arg(to)
        .status()
        .map_err(|e| format!("cannot run cp: {e}"))?;
    if status.success() { Ok(()) } else { Err(format!("cp -al {} failed", from.display())) }
}

/// Streams the tarball of `repo` at `commit` from GitHub into `to`, without binary files.
fn download(repo: &str, commit: &str, to: &Path) -> Result<(), String> {
    let url = format!("https://codeload.github.com/{repo}/tar.gz/{commit}");
    let mut curl = Command::new("curl")
        .args(["-sSfL", "--retry", "3", "--max-filesize", "3000000000", &url])
        .stdout(Stdio::piped())
        .spawn()
        .map_err(|e| format!("cannot run curl: {e}"))?;
    let mut tar = Command::new("tar");
    tar.args(["-xz", "--strip-components=1", "--no-same-owner", "--wildcards", "-C"]).arg(to);
    for extension in BINARY {
        tar.arg(format!("--exclude=*.{extension}")).arg(format!("--exclude=*.{}", extension.to_uppercase()));
    }
    let tar_status =
        tar.stdin(curl.stdout.take().expect("piped")).status().map_err(|e| format!("cannot run tar: {e}"))?;
    let curl_status = curl.wait().map_err(|e| e.to_string())?;
    if curl_status.success() && tar_status.success() {
        Ok(())
    } else {
        Err(format!("downloading {url} failed"))
    }
}

/// The bytes and files of a tree, counting each hard-linked file once per tree.
fn tree_size(dir: &Path) -> (u64, u64) {
    let (mut bytes, mut files) = (0, 0);
    let mut stack = vec![dir.to_owned()];
    while let Some(current) = stack.pop() {
        let Ok(entries) = fs::read_dir(&current) else { continue };
        for entry in entries.flatten() {
            let Ok(kind) = entry.file_type() else { continue };
            if kind.is_dir() {
                stack.push(entry.path());
            } else if kind.is_file() {
                bytes += entry.metadata().map_or(0, |m| m.len());
                files += 1;
            }
        }
    }
    (bytes, files)
}

/// The bytes the downloaded trees take, from the manifest of the last fetch.
fn downloaded_bytes(corpus: &Corpus) -> u64 {
    let Ok(text) = fs::read_to_string(corpus.dir.join("manifest.tsv")) else { return 0 };
    text.lines()
        .filter(|l| !l.starts_with('#'))
        .filter_map(|l| {
            let f: Vec<&str> = l.split('\t').collect();
            (f.get(7) == Some(&"github")).then(|| f.get(5)?.parse::<u64>().ok()).flatten()
        })
        .sum::<u64>()
        << 20
}

/// Writes `manifest.tsv` next to the trees: every project that is there, with its commit,
/// license, size and number of files.
fn write_manifest(corpus: &Corpus) -> Result<(), String> {
    let mut out = String::from("# lang\trepo\tkind\tcommit\tlicense\tmegabytes\tfiles\tsource\n");
    for project in &corpus.projects {
        let tree = corpus.tree(project);
        if !tree.join(MARKER).is_file() {
            continue;
        }
        let (bytes, files) = tree_size(&tree);
        let linked = project
            .source
            .strip_prefix("bench:")
            .is_some_and(|p| home().join(".cache/tx0-bench").join(p).is_dir());
        let source = if linked { "linked" } else { "github" };
        let _ = writeln!(
            out,
            "{}\t{}\t{}\t{}\t{}\t{}\t{}\t{source}",
            project.lang,
            project.repo,
            project.kind,
            project.commit,
            project.license,
            bytes >> 20,
            files
        );
    }
    fs::write(corpus.dir.join("manifest.tsv"), out).map_err(|e| format!("cannot write the manifest: {e}"))
}
