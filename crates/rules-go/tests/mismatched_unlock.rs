mod common;

use common::example;

#[test]
fn mismatched_unlock() {
    example(
        "mismatched-unlock",
        r#"package p

import "sync"

type store struct {
	mu   sync.RWMutex
	data map[string]int
}

func (s *store) get(k string) int {
	s.mu.RLock()
	defer s.mu.Unlock() // want "`s.mu.RLock` is followed by `defer s.mu.Unlock()`, which releases a lock that is not held"
	return s.data[k]
}

func (s *store) set(k string, v int) {
	s.mu.Lock()
	defer s.mu.Lock() // want "`s.mu.Lock` is followed by `defer s.mu.Lock()`, which locks it again when the function returns"
	s.data[k] = v
}

func (s *store) fine(k string) int {
	s.mu.RLock()
	defer s.mu.RUnlock()
	return s.data[k]
}

func (s *store) release() {
	s.mu.Unlock()
	defer s.mu.Lock()
}
"#,
    );
}
