mod common;

use common::example;

#[test]
fn copied_lock() {
    example(
        "copied-lock",
        r#"package p

import (
	"sync"
	s "sync"
)

type Counter struct {
	mu sync.Mutex
	n  int
}

type Nested struct {
	inner [2]Counter
}

type Guarded[T any] struct {
	sync.RWMutex
	value T
}

type Shared struct {
	mu *sync.Mutex
	wg []sync.WaitGroup
}

type Once s.Once

func (c Counter) Value() int { // want "the receiver `c` copies `Counter`, which contains a `sync.Mutex`"
	return c.n
}

func (c *Counter) Inc() {
	c.mu.Lock()
	defer c.mu.Unlock()
	c.n++
}

func (g Guarded[T]) Get() T { // want "the receiver `g` copies `Guarded[T]`, which contains a `sync.RWMutex`"
	return g.value
}

func (Shared) Fine() {}

func wait(wg sync.WaitGroup) { // want "the parameter `wg` copies a `sync.WaitGroup`"
	_ = func(mu s.Mutex) {} // want "the parameter `mu` copies a `sync.Mutex`"
	_ = func(p *sync.Mutex, rest ...sync.Mutex) {}
	_ = func(sync.Mutex) {} // want "this parameter copies a `sync.Mutex`"
}

func also(once Once) {} // want "the parameter `once` copies `Once`, which contains a `sync.Once`"

func nested(n Nested) {} // want "the parameter `n` copies `Nested`, which contains a `sync.Mutex`"

func copies(counters []Counter, byName map[string]Counter, pointers []*Counter, c *Counter) {
	for _, counter := range counters { // want "this range variable copies `Counter`, which contains a `sync.Mutex`"
		_ = counter.n
	}
	for i := range counters {
		_ = counters[i].n
	}
	for name, counter := range byName { // want "this range variable copies `Counter`"
		_, _ = name, counter
	}
	for _, counter := range pointers {
		_ = counter
	}
	var mu sync.Mutex
	other := mu // want "this assignment copies a `sync.Mutex`"
	_ = mu
	snapshot := *c // want "this assignment copies `Counter`, which contains a `sync.Mutex`"
	fresh := Counter{}
	copied := fresh // want "this assignment copies `Counter`"
	var again Counter = fresh // want "this assignment copies `Counter`"
	again = *c // want "this assignment copies `Counter`"
	alias := c
	shared := Shared{}
	sharedCopy := shared
	_, _, _, _, _, _ = other, snapshot, copied, again, alias, sharedCopy
}

func shadowed() {
	type Counter struct{ n int }
	var c Counter
	d := c
	_ = d
}
"#,
    );
}
