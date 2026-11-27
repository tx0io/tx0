mod common;

use common::example;

#[test]
fn fatal_in_goroutine() {
    example(
        "fatal-in-goroutine",
        r#"package p

import (
	"sync"
	"testing"
)

func TestWork(t *testing.T) {
	var wg sync.WaitGroup
	wg.Add(1)
	go func() {
		defer wg.Done()
		if err := work(); err != nil {
			t.Fatal(err) // want "`t.Fatal` stops only this goroutine, not the test"
		}
		t.Fatalf("%d", 1) // want "`t.Fatalf` stops only this goroutine"
		t.FailNow() // want "`t.FailNow` stops only this goroutine"
		t.Error("reported from any goroutine")
		func() {
			t.Fatal("nested function")
		}()
	}()
	wg.Wait()
	t.Fatal("in the test's own goroutine")
	t.Run("sub", func(t *testing.T) {
		go func() {
			t.SkipNow() // want "`t.SkipNow` stops only this goroutine"
		}()
	})
	go func(t *testing.T) {
		t.Fatal("parameter of the literal")
	}(t)
}

func helper(tb testing.TB, b *testing.B, u *other) {
	go func() {
		tb.Fatal("x") // want "`tb.Fatal` stops only this goroutine"
		b.Fatal("x") // want "`b.Fatal` stops only this goroutine"
		u.Fatal("x")
	}()
}

type other struct{}

func (*other) Fatal(...any) {}

func work() error { return nil }
"#,
    );
}
