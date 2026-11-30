//! The tree of each construct, any input giving a valid lossless tree in linear time, and
//! real files from outside the repository.
//!
//! ```text
//! TX0_HCL_CORPUS=/path cargo test --release -p tx0-hcl --test parse -- --ignored --nocapture
//! ```

use std::fs;
use std::path::{Path, PathBuf};
use std::time::Instant;

use tx0_hcl::kind::*;
use tx0_syntax::{SyntaxKind, SyntaxTree};
use tx0_testkit::{Rng, for_each_seed};

fn check(text: &[u8]) -> SyntaxTree {
    let (tree, steps) = tx0_hcl::parse_counting(text);
    if let Err(error) = tree.validate() {
        panic!("invalid tree: {error}\n{}", String::from_utf8_lossy(text));
    }
    assert!(tree.print() == text, "the tree does not print back to the input");
    let tokens = tree.tokens().len() as u64;
    assert!(steps <= 64 * tokens + 64, "{steps} steps for {tokens} tokens");
    tree
}

fn clean(text: &str) -> SyntaxTree {
    let tree = check(text.as_bytes());
    assert!(
        tree.errors().is_empty() && !tree.nodes().iter().any(|n| n.kind == SyntaxKind::ERROR),
        "{:?}\n{}",
        tree.errors(),
        tree.dump()
    );
    tree
}

const SAMPLE: &str = r#"# A module.
terraform {
  required_version = ">= 1.5"
}

variable "names" {
  type    = list(string)
  default = ["a", "b"]
}

locals {
  tags   = merge(var.tags, { Name = "x-${var.env}", "k" : 1 })
  ports  = [for p in var.ports : p * 2 if p > 0]
  lookup = { for k, v in var.map : upper(k) => v... }
  ids    = aws_instance.web[*].id
  first  = aws_instance.web[0].tags["Name"]
  long = (
    var.a
    && var.b
  )
  choice = var.enabled ? "on" : "off"
  neg    = -1.5e3
  /* inline */
}

resource "aws_s3_bucket" "logs" {
  bucket = "logs-${var.env}" // trailing
  policy = <<-EOF
    {"Version": "2012-10-17"}
  EOF
  lifecycle { prevent_destroy = true }
  dynamic "rule" {
    for_each = var.rules
    content {
      id = rule.value.id
    }
  }
}
"#;

#[test]
fn bodies_and_expressions() {
    let tree = clean(SAMPLE);
    let blocks = tree.root().children().filter(|n| n.kind() == BLOCK).count();
    assert_eq!(blocks, 4);
    for kind in [
        FUNCTION_CALL,
        OBJECT,
        TUPLE,
        FOR_EXPR,
        SPLAT,
        INDEX,
        GET_ATTR,
        CONDITIONAL,
        BINARY,
        UNARY,
        PAREN,
        HEREDOC_EXPR,
        TEMPLATE,
    ] {
        assert!(tree.root().descendants().any(|n| n.kind() == kind), "{}", tree.dump());
    }
}

#[test]
fn quoted_attribute_names_of_hcl_1_are_attributes() {
    let tree = clean(
        "listener \"tcp\" {\n  headers {\n    \"default\" = {\n      \"X-A\" = [\"a\"],\n    }\n    \"307\" = {}\n  }\n}\n",
    );
    assert_eq!(tree.root().descendants().filter(|n| n.kind() == ATTRIBUTE).count(), 2);
    assert!(!check(b"\"x\" {}\n").errors().is_empty(), "a quoted name without `=` is not an attribute");
}

#[test]
fn errors_are_kept_beside_what_parses() {
    let tree = check(b"a = \nresource \"x\" {\n  b = [1,\n}\nc = 1\n");
    assert!(!tree.errors().is_empty());
}

const ALPHABET: &[u8] = b"{}[]()=:?,.\"$%#/*<-!& \n\taxEOF1";

#[test]
fn mutated_files_keep_every_invariant() {
    for_each_seed(3_000, |seed| {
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
    for_each_seed(3_000, |seed| {
        let mut rng = Rng::new(seed);
        let len = rng.index(300);
        let text: Vec<u8> = (0..len).map(|_| *rng.pick(ALPHABET)).collect();
        check(&text);
    });
}

#[test]
fn deep_nesting_is_an_error_not_a_crash() {
    for text in [
        "a = ".to_owned() + &"[".repeat(100_000),
        "a { ".repeat(50_000),
        "a = ".to_owned() + &"-".repeat(100_000) + "1",
    ] {
        let tree = check(text.as_bytes());
        assert!(!tree.errors().is_empty() || text.ends_with('1'));
    }
}

fn hcl_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else { return };
    let mut entries: Vec<_> = entries.filter_map(Result::ok).map(|e| e.path()).collect();
    entries.sort();
    for path in entries {
        if path.is_symlink() {
            continue;
        }
        if path.is_dir() {
            hcl_files(&path, out);
        } else if path.extension().is_some_and(|e| e == "tf" || e == "tfvars" || e == "hcl") {
            out.push(path);
        }
    }
}

#[test]
#[ignore = "needs TX0_HCL_CORPUS"]
fn corpus() {
    let roots = std::env::var("TX0_HCL_CORPUS").expect("TX0_HCL_CORPUS names directories");
    let mut files = Vec::new();
    for root in roots.split(':') {
        hcl_files(Path::new(root), &mut files);
    }
    let texts: Vec<(PathBuf, Vec<u8>)> =
        files.into_iter().filter_map(|p| fs::read(&p).ok().map(|t| (p, t))).collect();
    let (mut bytes, mut with_errors, mut error_nodes, mut nodes) = (0, 0, 0, 0);
    for (path, text) in &texts {
        let tree = check(text);
        bytes += text.len();
        nodes += tree.nodes().len();
        error_nodes += tree.nodes().iter().filter(|n| n.kind == SyntaxKind::ERROR).count();
        if let Some(error) = tree.errors().first() {
            with_errors += 1;
            println!("{}: {error}", path.display());
        }
    }
    let start = Instant::now();
    for _ in 0..3 {
        for (_, text) in &texts {
            std::hint::black_box(tx0_hcl::parse(text));
        }
    }
    let seconds = start.elapsed().as_secs_f64() / 3.0;
    #[allow(clippy::cast_precision_loss)]
    let speed = bytes as f64 / 1e6 / seconds;
    println!(
        "{} files, {} KB, {with_errors} with errors, {error_nodes} of {nodes} nodes are errors, {speed:.0} MB/s",
        texts.len(),
        bytes / 1000
    );
}
