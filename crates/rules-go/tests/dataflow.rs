mod common;

use common::example;

#[test]
fn resource_open_on_return() {
    example(
        "resource-open-on-return",
        r#"package p

import (
	"encoding/json"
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

func decoded(path string) (map[string]int, error) {
	f, err := os.Open(path)
	if err != nil {
		return nil, err
	}
	var out map[string]int
	if err := json.NewDecoder(f).Decode(&out); err != nil {
		return nil, err // want "`f` is still open when the function returns here"
	}
	if err := header(f); err != nil {
		return nil, err // want "`f` is still open when the function returns here"
	}
	if err := finish(f); err != nil {
		return nil, err
	}
	return out, nil
}

func header(f *os.File) error {
	_, err := f.Stat()
	return err
}

func finish(f *os.File) error {
	_, err := f.Seek(0, 0)
	f.Close()
	return err
}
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

func helped(ctx context.Context, quick bool) error {
	ctx, cancel := context.WithCancel(ctx)
	note(cancel)
	if quick {
		return nil // want "`cancel` is not called before the function returns here"
	}
	stop(cancel)
	return work(ctx)
}

func note(f context.CancelFunc) { _ = f == nil }

func stop(f context.CancelFunc) { f() }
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

func (s *store) put(v int) error {
	s.mu.Lock()
	s.check()
	if v < 0 {
		return errors.New("negative") // want "`s.mu` is still locked when the function returns here"
	}
	s.items = append(s.items, v)
	s.release()
	return nil
}

func (s *store) check() {
	if len(s.items) > 10 {
		s.items = s.items[1:]
	}
}

func (s *store) release() {
	s.mu.Unlock()
}

func (s *store) drop(v int) error {
	s.mu.Lock()
	s.release()
	if v < 0 {
		return errors.New("negative")
	}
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
