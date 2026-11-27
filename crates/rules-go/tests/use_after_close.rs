mod common;

use common::example;

#[test]
fn use_after_close() {
    example(
        "use-after-close",
        r#"package p

func f(ch chan int, done chan struct{}) {
	close(ch)
	ch <- 1 // want "`ch` is already closed, so sending to it panics"
	close(done)
	println("closed")
	close(done) // want "`done` is already closed, so closing it again panics"
}

func g(ch chan int) {
	close(ch)
	ch = make(chan int)
	ch <- 1
}

func h(chs []chan int) {
	for _, ch := range chs {
		close(ch)
	}
}
"#,
    );
}
