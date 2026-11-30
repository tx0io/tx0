//! The tree of each construct, any input giving a valid lossless tree in linear time, and
//! real files from outside the repository.
//!
//! ```text
//! TX0_DOCKERFILE_CORPUS=/path cargo test --release -p tx0-dockerfile --test parse -- --ignored --nocapture
//! ```

use std::fs;
use std::path::{Path, PathBuf};
use std::time::Instant;

use tx0_syntax::SyntaxTree;
use tx0_testkit::{Rng, for_each_seed};

fn check(text: &[u8]) -> SyntaxTree {
    let (tree, steps) = tx0_dockerfile::parse_counting(text);
    if let Err(error) = tree.validate() {
        panic!("invalid tree: {error}\n{}", String::from_utf8_lossy(text));
    }
    assert!(tree.print() == text, "the tree does not print back to the input");
    let tokens = tree.tokens().len() as u64;
    assert!(steps <= 64 * tokens + 64, "{steps} steps for {tokens} tokens");
    tree
}

fn dump(text: &str) -> String {
    let tree = check(text.as_bytes());
    assert!(tree.errors().is_empty(), "{:?}\n{text}", tree.errors());
    tree.dump()
}

const SAMPLE: &str = r#"# syntax=docker/dockerfile:1
# escape=\
ARG BASE=python:3.12-slim
FROM --platform=$BUILDPLATFORM ${BASE} AS build
# comment
RUN apt-get update \
    # a comment inside
    && apt-get install -y --no-install-recommends curl \
    && rm -rf /var/lib/apt/lists/*
RUN --mount=type=cache,target=/root/.cache pip install -r requirements.txt
COPY --from=build --chown=app:app /src /app
ENV A=1 B="two words" \
    C=3
ENV LEGACY value with spaces
LABEL org.opencontainers.image.title="x"
EXPOSE 8080/tcp 9090
USER app
WORKDIR /app
HEALTHCHECK --interval=30s CMD ["curl", "-f", "http://localhost/"]
ONBUILD RUN echo hi
RUN [ -f /etc/os-release ] && cat /etc/os-release
RUN <<EOF
set -e
echo "inside"
EOF
CMD ["python", "-m", "app"]
"#;

#[test]
fn constructs_have_their_shapes() {
    let tree = dump(SAMPLE);
    for shape in [
        "FROM_INSTR",
        "FLAG",
        "IMAGE",
        "ALIAS",
        "RUN_INSTR",
        "SHELL_FORM",
        "COPY_INSTR",
        "ENV_INSTR",
        "KEY_VALUE",
        "LABEL_INSTR",
        "EXPOSE_INSTR",
        "USER_INSTR",
        "WORKDIR_INSTR",
        "HEALTHCHECK_INSTR",
        "EXEC_FORM",
        "ONBUILD_INSTR",
        "HEREDOC_BODY",
        "CMD_INSTR",
        "ARG_INSTR",
    ] {
        assert!(tree.contains(shape), "{shape} missing:\n{tree}");
    }
    let parsed = tx0_dockerfile::parse(SAMPLE.as_bytes());
    let root = parsed.root();
    assert_eq!(root.children().count(), 16, "{tree}");
    // `RUN [ -f x ]` is not JSON, so it is a shell command.
    let shell = root.children().filter(|n| n.kind() == tx0_dockerfile::kind::RUN_INSTR).nth(3).unwrap();
    assert!(shell.child(tx0_dockerfile::kind::SHELL_FORM).is_some());
}

#[test]
fn the_escape_directive_changes_continuations() {
    let text = "# escape=`\nFROM windows\nRUN dir `\n  c:\\\nCOPY a b\n";
    let tree = tx0_dockerfile::parse(text.as_bytes());
    assert!(tree.errors().is_empty());
    assert_eq!(tree.root().children().count(), 3);
}

/// Docker continues a line whose last character is the escape character, also when another
/// one comes before it, as in templates that render `\\` to `\`.
#[test]
fn a_doubled_escape_at_the_end_of_a_line_continues_it() {
    let text = "FROM a\nRUN for f in a b; do \\\\\n  echo $f ; \\\\\n  done\nCOPY a b\n";
    let tree = check(text.as_bytes());
    assert!(tree.errors().is_empty());
    assert_eq!(tree.root().children().count(), 3, "{}", dump(text));
    let tree = check(b"# escape=`\nFROM a\nRUN dir ``\n  c:\nCOPY a b\n");
    assert_eq!(tree.root().children().count(), 3);
}

#[test]
fn errors_are_kept_beside_the_instructions() {
    let tree = check(b"FROM a AS\nRUN x <<EOF\nno end\n");
    assert!(!tree.errors().is_empty());
    assert_eq!(tree.root().children().count(), 2);
}

const ALPHABET: &[u8] = b"[]\",\\`#<-=$ \n\taFROMRUN EOF--x";

#[test]
fn mutated_files_keep_every_invariant() {
    for_each_seed(2_000, |seed| {
        let mut rng = Rng::new(seed);
        let mut text = SAMPLE.as_bytes().to_vec();
        for _ in 0..=rng.below(6) {
            let at = rng.index(text.len() + 1);
            match rng.below(4) {
                0 => text.insert(at, *rng.pick(ALPHABET)),
                1 if at < text.len() => text[at] = u8::try_from(rng.below(256)).unwrap(),
                2 => {
                    let end = (at + rng.index(16)).min(text.len());
                    text.drain(at..end);
                }
                _ => text.truncate(at),
            }
        }
        check(&text);
    });
}

#[test]
fn random_bytes_keep_every_invariant() {
    for_each_seed(2_000, |seed| {
        let mut rng = Rng::new(seed);
        let len = rng.index(300);
        let text: Vec<u8> = (0..len).map(|_| *rng.pick(ALPHABET)).collect();
        check(&text);
    });
}

fn dockerfiles(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else { return };
    let mut entries: Vec<_> = entries.filter_map(Result::ok).map(|e| e.path()).collect();
    entries.sort();
    for path in entries {
        if path.is_symlink() {
            continue;
        }
        if path.is_dir() {
            dockerfiles(&path, out);
        } else {
            let name = path.file_name().unwrap().to_string_lossy();
            if name.starts_with("Dockerfile")
                || name.ends_with(".Dockerfile")
                || name.ends_with(".dockerfile")
                || name.starts_with("Containerfile")
            {
                out.push(path);
            }
        }
    }
}

#[test]
#[ignore = "needs TX0_DOCKERFILE_CORPUS"]
fn corpus() {
    let roots = std::env::var("TX0_DOCKERFILE_CORPUS").expect("TX0_DOCKERFILE_CORPUS names directories");
    let mut files = Vec::new();
    for root in roots.split(':') {
        dockerfiles(Path::new(root), &mut files);
    }
    let (mut bytes, mut with_errors, mut error_nodes, mut nodes) = (0, 0, 0, 0);
    let texts: Vec<Vec<u8>> = files.iter().filter_map(|p| fs::read(p).ok()).collect();
    for (path, text) in files.iter().zip(&texts) {
        let tree = check(text);
        bytes += text.len();
        nodes += tree.nodes().len();
        error_nodes += tree.nodes().iter().filter(|n| n.kind == tx0_syntax::SyntaxKind::ERROR).count();
        if let Some(error) = tree.errors().first() {
            with_errors += 1;
            println!("{}: {error}", path.display());
        }
    }
    let start = Instant::now();
    for _ in 0..5 {
        for text in &texts {
            std::hint::black_box(tx0_dockerfile::parse(text));
        }
    }
    let seconds = start.elapsed().as_secs_f64() / 5.0;
    #[allow(clippy::cast_precision_loss)]
    let speed = bytes as f64 / 1e6 / seconds;
    println!(
        "{} files, {} KB, {with_errors} with errors, {error_nodes} of {nodes} nodes are errors, {speed:.0} MB/s",
        texts.len(),
        bytes / 1000
    );
}
