mod common;

use common::example;

#[test]
fn resource_open_on_return() {
    example(
        "resource-open-on-return",
        r#"package p

import (
	"errors"
	"os"
)

func size(path string, limit int64) (int64, error) {
	f, err := os.Open(path)
	if err != nil {
		return 0, err
	}
	info, err := f.Stat()
	if err != nil {
		return 0, err // want "`f` is still open when the function returns here"
	}
	if info.Size() > limit {
		f.Close()
		return 0, errors.New("too large")
	}
	f.Close()
	return info.Size(), nil
}

func deferred(path string) error {
	f, err := os.Open(path)
	if err != nil {
		return err
	}
	defer f.Close()
	_, err = f.Stat()
	return err
}

func handed(path string) (*os.File, error) {
	f, err := os.Open(path)
	if err != nil {
		return nil, err
	}
	if _, err := f.Stat(); err != nil {
		f.Close()
		return nil, err
	}
	return f, nil
}

func kept(path string) error {
	f, err := os.Create(path)
	if err != nil {
		return err
	}
	register(f)
	return nil
}

func register(*os.File) {}
"#,
    );
}

#[test]
fn cancel_not_called_on_path() {
    example(
        "cancel-not-called-on-path",
        r#"package p

import (
	"context"
	"time"
)

func fetch(ctx context.Context, cached bool) error {
	ctx, cancel := context.WithTimeout(ctx, time.Second)
	if cached {
		return nil // want "`cancel` is not called before the function returns here"
	}
	defer cancel()
	return work(ctx)
}

func both(ctx context.Context) error {
	ctx, cancel := context.WithCancel(ctx)
	defer cancel()
	return work(ctx)
}

func handed(ctx context.Context) (context.Context, context.CancelFunc) {
	ctx, cancel := context.WithCancel(ctx)
	return ctx, cancel
}

func work(context.Context) error { return nil }
"#,
    );
}

#[test]
fn lock_held_on_return() {
    example(
        "lock-held-on-return",
        r#"package p

import (
	"errors"
	"sync"
)

type store struct {
	mu     sync.Mutex
	closed bool
	items  []int
}

func (s *store) add(v int) error {
	s.mu.Lock()
	if s.closed {
		return errors.New("closed") // want "`s.mu` is still locked when the function returns here"
	}
	s.items = append(s.items, v)
	s.mu.Unlock()
	return nil
}

func (s *store) len() int {
	s.mu.Lock()
	defer s.mu.Unlock()
	return len(s.items)
}

func (s *store) lock() {
	s.mu.Lock()
}

func (s *store) first() (int, error) {
	s.mu.Lock()
	release := s.mu.Unlock
	if len(s.items) == 0 {
		release()
		return 0, errors.New("empty")
	}
	v := s.items[0]
	s.mu.Unlock()
	return v, nil
}

func (s *store) drop() error {
	s.mu.Lock()
	exit := func() { s.mu.Unlock() }
	if s.closed {
		exit()
		return errors.New("closed")
	}
	s.items = nil
	s.mu.Unlock()
	return nil
}
"#,
    );
}

#[test]
fn dead_store() {
    example(
        "dead-store",
        r#"package p

func f(items []int) int {
	n := len(items) // want "the value assigned to `n` here is never read"
	n = 0
	for _, item := range items {
		n += item
	}
	total := 0
	total = n * 2
	count := 1
	if n > 10 {
		count = 2
	}
	return total + count
}

func g(fast bool) *int {
	slowMo := 5
	if fast {
		slowMo = 0
	}
	return new(slowMo)
}
"#,
    );
}

#[test]
fn overwritten_parameter() {
    example(
        "overwritten-parameter",
        r#"package p

func scale(v, factor float64) float64 { // want "the parameter `factor` is assigned before its value is read"
	factor = 2
	return v * factor
}

func grow(v float64) float64 {
	v = v * 2
	return v
}

func unused(v, w float64) float64 {
	return v
}

func shadow(v float64) float64 {
	if true {
		v := 3.0
		return v
	}
	return 0
}
"#,
    );
}
