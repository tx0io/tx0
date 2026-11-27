mod common;

use common::example;

#[test]
fn unconditional_recursion() {
    example(
        "unconditional-recursion",
        r#"package p

type celsius float64

func (c celsius) Value() float64 {
	return c.Value() // want "`Value` calls itself before anything can stop it"
}

func positive(n int) bool { return n > 0 && positive(n-1) }

func countdown(n int) int {
	if n == 0 {
		return 0
	}
	return countdown(n - 1)
}

func loop(n int) {
	println(n)
	loop(n + 1) // want "`loop` calls itself before anything can stop it"
}

type wrapper struct{ inner *wrapper }

func (w *wrapper) Close() error { return w.inner.Close() }
"#,
    );
}
