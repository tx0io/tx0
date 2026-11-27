mod common;

use common::example;

#[test]
fn goroutine_stuck_sending() {
    example(
        "goroutine-stuck-sending",
        r#"package p

import "context"

func fetch() int { return 1 }

func f(ctx context.Context) (int, error) {
	ch := make(chan int)
	go func() {
		ch <- fetch() // want "this send blocks forever if the `select` stops waiting for `ch`"
	}()
	select {
	case v := <-ch:
		return v, nil
	case <-ctx.Done():
		return 0, ctx.Err()
	}
}

func buffered(ctx context.Context) (int, error) {
	ch := make(chan int, 1)
	go func() {
		ch <- fetch()
	}()
	select {
	case v := <-ch:
		return v, nil
	case <-ctx.Done():
		return 0, ctx.Err()
	}
}

func waits() int {
	ch := make(chan int)
	go func() {
		ch <- fetch()
	}()
	return <-ch
}
"#,
    );
}
