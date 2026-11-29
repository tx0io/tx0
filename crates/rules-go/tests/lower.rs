//! Lowering Go to the IR: dumps of representative functions, which must verify.
//!
//! Real code is checked on request: every function of a directory of Go sources must
//! lower to bodies that verify, and the time for lowering and one analysis is reported.
//!
//! ```text
//! TX0_GO_CORPUS=~/src cargo test --release -p tx0-go-rules --test lower -- --ignored --nocapture
//! ```

use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use tx0_go_rules::lower::Lowered;
use tx0_ir::verify;
use tx0_testkit::snapshot;

fn dump(source: &str) -> String {
    let tree = tx0_go::parse(source.as_bytes());
    assert!(tree.errors().is_empty(), "{:?}", tree.errors());
    let lowered = Lowered::new(&tree);
    let mut out = String::new();
    for lowered in &lowered.bodies {
        if let Err(error) = verify(&lowered.body) {
            panic!("{error}\n{}", lowered.body.dump());
        }
        let _ = writeln!(out, "{}", lowered.body.dump());
    }
    out
}

fn check(name: &str, source: &str) {
    snapshot(&format!("lower/{name}"), &format!("{source}\n----\n\n{}", dump(source)));
}

#[test]
fn assignments() {
    check(
        "assignments",
        r#"package p

func f(a int, b *T) (int, error) {
	x := a + 1
	x, y := x*2, "s"
	x += len(y)
	b.n = x
	b.items[x] = y
	*b.p = 3
	m := map[string]int{"a": 1}
	m["b"]++
	var p *T
	var s []int
	var n int
	_, _, _ = p, s, n
	return x, nil
}
"#,
    );
}

#[test]
fn branches_and_loops() {
    check(
        "branches_and_loops",
        r#"package p

func f(n int, xs []string) int {
	total := 0
	for i := 0; i < n; i++ {
		if i%2 == 0 && i > 2 {
			continue
		}
		total += i
	}
	for _, x := range xs {
		if x == "" {
			break
		}
		total++
	}
outer:
	for {
		for {
			if total > 100 {
				break outer
			}
			total *= 2
		}
	}
	return total
}
"#,
    );
}

#[test]
fn switches_and_select() {
    check(
        "switches_and_select",
        r#"package p

func f(x int, v any, in chan int, out chan int) string {
	s := ""
	switch x {
	case 1, 2:
		s = "small"
		fallthrough
	case 3:
		s += "!"
	default:
		s = "other"
	}
	switch t := v.(type) {
	case nil:
		return "nil"
	case string:
		s = t
	case int, int64:
		_ = t
	}
	select {
	case y := <-in:
		x = y
	case out <- x:
	default:
	}
	return s
}
"#,
    );
}

#[test]
fn closures_defer_and_panic() {
    check(
        "closures_defer_and_panic",
        r#"package p

func f(xs []int) (n int, err error) {
	defer func() {
		if r := recover(); r != nil {
			err = toError(r)
		}
	}()
	count := 0
	add := func(x int) {
		count += x
	}
	limit := len(xs)
	check := func(i int) bool { return i < limit }
	for i, x := range xs {
		if !check(i) {
			panic("too many")
		}
		add(x)
	}
	return count, nil
}

func (s *Server) close() {
	s.mu.Lock()
	defer s.mu.Unlock()
	if s.conn == nil {
		panic("closed twice")
	}
	s.conn.Close()
}
"#,
    );
}

fn go_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else { return };
    let mut entries: Vec<_> = entries.filter_map(Result::ok).map(|entry| entry.path()).collect();
    entries.sort();
    for path in entries {
        if path.is_dir() {
            go_files(&path, out);
        } else if path.extension().is_some_and(|extension| extension == "go") {
            out.push(path);
        }
    }
}

#[test]
#[ignore = "needs TX0_GO_CORPUS"]
fn corpus() {
    let roots = std::env::var("TX0_GO_CORPUS").expect("TX0_GO_CORPUS names directories");
    let mut files = Vec::new();
    for root in roots.split(':') {
        go_files(Path::new(root), &mut files);
    }
    let texts: Vec<Vec<u8>> = files.iter().filter_map(|p| fs::read(p).ok()).collect();
    let bytes: usize = texts.iter().map(Vec::len).sum();
    let mut times = [Duration::ZERO; 4];
    let (mut bodies, mut blocks, mut opaque, mut failures) = (0usize, 0usize, 0usize, 0usize);
    for (path, text) in files.iter().zip(&texts) {
        let start = Instant::now();
        let tree = tx0_go::parse(text);
        let parsed = Instant::now();
        let scopes = tx0_go_rules::scope::Scopes::new(&tree);
        let resolved = Instant::now();
        let lowered = Lowered::with_scopes(&tree, &scopes);
        let built = Instant::now();
        for lowered in &lowered.bodies {
            let _ = tx0_dataflow::nullness(&lowered.body, tx0_dataflow::Limits::default());
        }
        let analyzed = Instant::now();
        for (time, (from, to)) in
            times.iter_mut().zip([(start, parsed), (parsed, resolved), (resolved, built), (built, analyzed)])
        {
            *time += to - from;
        }
        for lowered in &lowered.bodies {
            bodies += 1;
            blocks += lowered.body.blocks.len();
            opaque += usize::from(lowered.body.flags.contains(tx0_ir::BodyFlags::OPAQUE));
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
    for (name, time) in ["parse", "resolve names", "lower to SSA", "nullness"].iter().zip(times) {
        #[allow(clippy::cast_precision_loss)]
        let per_second = bodies as f64 / time.as_secs_f64();
        println!(
            "{name:>14}: {:6.0} ms, {:5.1} MB/s, {per_second:8.0} bodies/s",
            time.as_secs_f64() * 1e3,
            megabytes / time.as_secs_f64()
        );
    }
    assert_eq!(failures, 0);
}

/// A `goto` into the body of a loop skips the code before the loop, which leaves the
/// iterator of a `range` defined only in a block that is never reached.
#[test]
fn goto_into_range_loop() {
    let source = "package p\n\nfunc f(a []*int) {\n\tx := a[0]\n\tgoto start\n\tfor _, x = range a {\n\tstart:\n\t\tprintln(*x)\n\t}\n}\n";
    let tree = tx0_go::parse(source.as_bytes());
    for lowered in &Lowered::new(&tree).bodies {
        if let Err(error) = verify(&lowered.body) {
            panic!("{error}\n{}", lowered.body.dump());
        }
    }
}
