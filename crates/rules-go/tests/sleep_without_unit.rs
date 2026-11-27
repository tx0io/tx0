mod common;

use common::example;

#[test]
fn sleep_without_unit() {
    example(
        "sleep-without-unit",
        r#"package p

import (
	"time"
	t "time"
)

const delay = 5

func f(d time.Duration) {
	time.Sleep(5) // want "`time.Sleep(5)` sleeps 5 nanoseconds"
	t.Sleep((100)) // want "sleeps 100 nanoseconds"
	time.Sleep(999) // want "sleeps 999 nanoseconds"
	time.Sleep(0)
	time.Sleep(1000)
	time.Sleep(5 * time.Second)
	time.Sleep(time.Millisecond)
	time.Sleep(d)
	time.Sleep(delay)
	time.Sleep(0x10)
}

func g() {
	time := clock{}
	time.Sleep(5)
}

type clock struct{}

func (clock) Sleep(int) {}
"#,
    );
}
