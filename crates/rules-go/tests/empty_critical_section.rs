mod common;

use common::example;

#[test]
fn empty_critical_section() {
    example(
        "empty-critical-section",
        r#"package p

import "sync"

var mu sync.RWMutex

func f(m map[string]int) {
	mu.Lock()
	mu.Unlock() // want "`mu.Unlock` right after locking leaves nothing protected"
	mu.RLock()
	mu.RUnlock() // want "`mu.RUnlock` right after locking leaves nothing protected"
	mu.Lock()
	m["a"] = 1
	mu.Unlock()
	mu.Lock()
	defer mu.Unlock()
}
"#,
    );
}
