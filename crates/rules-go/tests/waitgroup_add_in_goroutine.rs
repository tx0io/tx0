mod common;

use common::example;

#[test]
fn waitgroup_add_in_goroutine() {
    example(
        "waitgroup-add-in-goroutine",
        r#"package p

import (
	"sync"
	s "sync"
)

var shared sync.WaitGroup

func run(items []int, done *sync.WaitGroup) {
	var wg sync.WaitGroup
	for range items {
		go func() {
			wg.Add(1) // want "`wg.Add` runs inside the goroutine it counts"
			defer wg.Done()
		}()
		wg.Add(1)
		go func() {
			defer wg.Done()
		}()
	}
	go func() {
		done.Add(1) // want "`done.Add` runs inside the goroutine it counts"
		done.Done()
	}()
	go func() {
		shared.Add(1) // want "`shared.Add` runs inside the goroutine it counts"
		shared.Done()
	}()
	group := &s.WaitGroup{}
	go func(g *sync.WaitGroup) {
		group.Add(1) // want "`group.Add` runs inside"
		g.Add(1) // want "`g.Add` runs inside"
	}(group)
	fresh := new(sync.WaitGroup)
	go func() {
		fresh.Add(1) // want "`fresh.Add` runs inside"
	}()
	go func() {
		wg.Add(len(items))
		for range items {
			go func() { defer wg.Done() }()
		}
	}()
	go func() {
		if len(items) > 0 {
			wg.Add(1)
		}
	}()
	wg.Wait()
}

type counter struct{ n int }

func (c *counter) Add(n int) { c.n += n }

func other() {
	wg := &counter{}
	go func() {
		wg.Add(1)
	}()
	var wg2 struct{ Add func(int) }
	go func() { wg2.Add(1) }()
}
"#,
    );
}
