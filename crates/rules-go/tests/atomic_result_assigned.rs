mod common;

use common::example;

#[test]
fn atomic_result_assigned() {
    example(
        "atomic-result-assigned",
        r#"package p

import "sync/atomic"

type stats struct{ hits int64 }

func f(s *stats, n int64) int64 {
	n = atomic.AddInt64(&n, 1) // want "assigning the result of `atomic.AddInt64` to `n` is not atomic"
	s.hits = atomic.AddInt64(&s.hits, 1) // want "assigning the result of `atomic.AddInt64` to `s.hits` is not atomic"
	atomic.AddInt64(&s.hits, 1)
	total := atomic.AddInt64(&s.hits, 1)
	return total
}
"#,
    );
}
