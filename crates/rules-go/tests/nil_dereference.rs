mod common;

use common::example;

#[test]
fn nil_dereference() {
    example(
        "nil-dereference",
        r#"package p

import "unsafe"

type T struct{ n int }

func count(words []string) map[string]int {
	var counts map[string]int
	for _, w := range words {
		counts[w]++ // want "`counts` is nil here, so assigning an element to it panics"
	}
	return counts
}

func made(words []string) map[string]int {
	counts := make(map[string]int)
	for _, w := range words {
		counts[w]++
	}
	return counts
}

func field() int {
	var t *T
	return t.n // want "`t` is nil here, so dereferencing it panics"
}

func checked(t *T) int {
	if t == nil {
		return t.n // want "`t` is nil here, so dereferencing it panics"
	}
	return t.n
}

func assignedOnSomePaths(ok bool) int {
	var t *T
	if ok {
		t = &T{}
	}
	return t.n
}

func assignedOnEveryPath(ok bool) int {
	var t *T
	if ok {
		t = &T{n: 1}
	} else {
		t = new(T)
	}
	return t.n
}

func correlated(ok bool) int {
	var t *T
	if ok {
		t = &T{}
	}
	if ok {
		return t.n
	}
	return 0
}

func guarded(xs []*T) int {
	var last *T
	for _, x := range xs {
		if last != nil {
			last.n++
		}
		last = x
	}
	return 0
}

func byPointer(load func(**T)) int {
	var t *T
	load(&t)
	return t.n
}

func inClosure() int {
	var t *T
	set := func() { t = &T{} }
	set()
	return t.n
}

func deref() int {
	var p *int
	return *p // want "`p` is nil here, so dereferencing it panics"
}

func method() {
	var t *T
	t.String()
}

func (t *T) String() string { return "" }

func size() uintptr {
	var t *T
	return unsafe.Sizeof(*t)
}

func intended(p *parser) {
	defer p.recover()
	var a []int
	a[1] = 2
}
"#,
    );
}

#[test]
fn nil_map_write() {
    example(
        "nil-dereference",
        r#"package p

func f() {
	var m map[int]bool
	m[1] = true // want "`m` is nil here"
}
"#,
    );
}

/// Findings on real code, for measuring precision:
///
/// ```text
/// TX0_GO_CORPUS=~/src cargo test --release -p tx0-go-rules --test nil_dereference -- --ignored --nocapture
/// ```
#[test]
#[ignore = "needs TX0_GO_CORPUS"]
fn corpus() {
    let roots = std::env::var("TX0_GO_CORPUS").expect("TX0_GO_CORPUS names directories");
    let rule = tx0_go_rules::rules().into_iter().find(|r| r.info().id == "tx0/go:nil-dereference").unwrap();
    let pack = tx0_go_rules::pack_with(Vec::new());
    let mut files = Vec::new();
    for root in roots.split(':') {
        let mut found = Vec::new();
        common::go_files(std::path::Path::new(root), &mut found);
        files.extend(found.into_iter().map(|f| (root.to_owned(), f)));
    }
    let mut count = 0;
    for (root, path) in &files {
        let shown = path.strip_prefix(root).unwrap_or(path).display().to_string();
        let Ok(text) = std::fs::read_to_string(path) else { continue };
        if !pack.handles(&shown) {
            continue;
        }
        for finding in tx0_rule::testing::run(&pack, rule.as_ref(), &text).findings {
            count += 1;
            let line = text[..finding.span.start as usize].lines().count();
            println!("{}:{line}: {}", path.display(), finding.message);
        }
    }
    println!("{count} findings in {} files", files.len());
}
