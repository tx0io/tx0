//! Lowering Java to the IR: dumps of representative methods, which must verify.
//!
//! Real code is checked on request: every body of a directory of Java sources must lower
//! to bodies that verify, and the time for lowering and the analyses is reported.
//!
//! ```text
//! TX0_JAVA_CORPUS=~/src cargo test --release -p tx0-java-rules --test lower -- --ignored --nocapture
//! ```

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use tx0_ir::{BodyFlags, Inst, OpKind, verify};
use tx0_java_rules::lower::Lowered;
use tx0_testkit::snapshot;

fn dump(source: &str) -> String {
    let tree = tx0_java::parse(source.as_bytes());
    assert!(tree.errors().is_empty(), "{:?}", tree.errors());
    let lowered = Lowered::new(&tree);
    let mut out = String::new();
    for lowered in &lowered.bodies {
        if let Err(error) = verify(&lowered.body) {
            panic!("{error}\n{}", lowered.body.dump());
        }
        assert!(!lowered.body.flags.contains(BodyFlags::OPAQUE), "opaque:\n{}", lowered.body.dump());
        let _ = writeln!(out, "{}", lowered.body.dump());
    }
    out
}

fn check(name: &str, source: &str) {
    snapshot(&format!("lower/{name}"), &format!("{source}\n----\n\n{}", dump(source)));
}

#[test]
fn assignments_and_fields() {
    check(
        "assignments_and_fields",
        r#"class Counter {
  private int count;
  static int total;

  int add(int[] values, String label) {
    int sum = 0;
    sum += values.length;
    values[0] = sum++;
    count = sum;
    this.count += 2;
    total = count;
    String text = label + "!";
    return text.isEmpty() ? -1 : sum;
  }
}
"#,
    );
}

#[test]
fn branches_and_loops() {
    check(
        "branches_and_loops",
        r"class Loops {
  int run(int n, java.util.List<String> items) {
    int total = 0;
    for (int i = 0; i < n; i++) {
      if (i % 2 == 0 && i > 2) {
        continue;
      }
      total += i;
    }
    for (String item : items) {
      if (item == null || item.isEmpty()) {
        break;
      }
      total++;
    }
    outer:
    while (true) {
      do {
        if (total > 100) {
          break outer;
        }
        total *= 2;
      } while (total < 50);
    }
    return total;
  }
}
",
    );
}

#[test]
fn switches() {
    check(
        "switches",
        r#"class Switches {
  String name(int code, Object value) {
    String s = "";
    switch (code) {
      case 1:
      case 2:
        s = "small";
      case 3:
        s += "!";
        break;
      default:
        s = "other";
    }
    int size = switch (value) {
      case null -> 0;
      case String text when text.isEmpty() -> 1;
      case String text -> text.length();
      default -> {
        yield -1;
      }
    };
    return s + size;
  }
}
"#,
    );
}

#[test]
fn exceptions() {
    check(
        "exceptions",
        r#"class Exceptions {
  int read(java.io.File file) throws java.io.IOException {
    java.util.concurrent.locks.Lock lock = this.lock;
    lock.lock();
    try (java.io.InputStream in = open(file)) {
      return in.read();
    } catch (java.io.FileNotFoundException | SecurityException e) {
      log(e);
      return -1;
    } finally {
      lock.unlock();
    }
  }

  void fail(Object o) {
    if (!(o instanceof String s)) {
      throw new IllegalArgumentException("not a string");
    }
    java.util.Objects.requireNonNull(s);
    assert s.length() > 0 : "empty";
  }
}
"#,
    );
}

#[test]
fn lambdas_and_classes() {
    check(
        "lambdas_and_classes",
        r#"class Closures {
  Runnable make(String prefix, int n) {
    java.util.function.Function<String, String> f = s -> prefix + s;
    Runnable r = new Runnable() {
      public void run() {
        System.out.println(f.apply("x") + n);
      }
    };
    return () -> {
      r.run();
    };
  }
}
"#,
    );
}

fn java_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else { return };
    let mut entries: Vec<_> = entries.filter_map(Result::ok).map(|entry| entry.path()).collect();
    entries.sort();
    for path in entries {
        if path.is_dir() {
            java_files(&path, out);
        } else if path.extension().is_some_and(|extension| extension == "java") {
            out.push(path);
        }
    }
}

#[test]
#[ignore = "needs TX0_JAVA_CORPUS"]
fn corpus() {
    let roots = std::env::var("TX0_JAVA_CORPUS").expect("TX0_JAVA_CORPUS names directories");
    let mut files = Vec::new();
    for root in roots.split(':') {
        java_files(Path::new(root), &mut files);
    }
    let mut times = [Duration::ZERO; 6];
    let (mut bytes, mut bodies, mut blocks, mut opaque, mut failures) =
        (0usize, 0usize, 0usize, 0usize, 0usize);
    let mut reasons: BTreeMap<String, usize> = BTreeMap::new();
    for path in &files {
        let Ok(text) = fs::read(path) else { continue };
        bytes += text.len();
        let start = Instant::now();
        let tree = tx0_java::parse(&text);
        let parsed = Instant::now();
        let scopes = tx0_java_rules::scope::Scopes::new(&tree);
        let resolved = Instant::now();
        let lowered = Lowered::with_scopes(&tree, &scopes);
        let built = Instant::now();
        for lowered in &lowered.bodies {
            let _ = tx0_dataflow::nullness(&lowered.body, tx0_dataflow::Limits::default());
        }
        let nulls = Instant::now();
        for lowered in &lowered.bodies {
            let _ = tx0_dataflow::constants(&lowered.body, 100_000);
        }
        let constants = Instant::now();
        for lowered in &lowered.bodies {
            let _ = tx0_dataflow::needed_values(&lowered.body);
        }
        let needed = Instant::now();
        let marks = [start, parsed, resolved, built, nulls, constants, needed];
        for (i, time) in times.iter_mut().enumerate() {
            *time += marks[i + 1] - marks[i];
        }
        let syntax_errors = !tree.errors().is_empty();
        for lowered in &lowered.bodies {
            bodies += 1;
            blocks += lowered.body.blocks.len();
            if lowered.body.flags.contains(BodyFlags::OPAQUE) {
                opaque += 1;
                if !syntax_errors {
                    for inst in lowered.body.blocks.iter().flat_map(|b| &b.insts) {
                        if let Inst::Op { op: OpKind::Opaque(sym), .. } = inst {
                            *reasons.entry(lowered.body.symbol(*sym).to_owned()).or_default() += 1;
                        }
                    }
                }
            }
            if let Err(error) = verify(&lowered.body) {
                failures += 1;
                if failures <= 10 {
                    println!("{}: {}: {error}", path.display(), lowered.body.func);
                }
            }
        }
    }
    #[allow(clippy::cast_precision_loss)]
    let megabytes = bytes as f64 / 1e6;
    println!(
        "{} files, {megabytes:.1} MB, {bodies} bodies, {blocks} blocks, {opaque} opaque, {failures} failing verification",
        files.len()
    );
    println!("opaque constructs: {reasons:?}");
    let names = ["parse", "resolve names", "lower to SSA", "nullness", "constants", "needed values"];
    for (name, time) in names.iter().zip(times) {
        #[allow(clippy::cast_precision_loss)]
        let per_second = bodies as f64 / time.as_secs_f64();
        println!(
            "{name:>14}: {:6.0} ms, {:5.1} MB/s, {per_second:8.0} bodies/s",
            time.as_secs_f64() * 1e3,
            megabytes / time.as_secs_f64()
        );
    }
    assert_eq!(failures, 0, "every body verifies");
}
