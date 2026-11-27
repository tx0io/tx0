mod common;

use common::example;

#[test]
fn busy_wait() {
    example(
        "busy-wait",
        r#"package p

func f(done *bool, ch chan int, quit chan struct{}) int {
	for !*done {} // want "this loop spins with an empty body while it waits"
	for {
		select { case v := <-ch: return v; default: } // want "the empty `default` makes this loop spin while it waits"
	}
}

func g(ch chan int, quit chan struct{}) {
	for {
		select {
		case <-ch:
		case <-quit:
			return
		}
	}
}

func h(ch chan int, ready *bool) int {
	for i := 0; i < 10; i++ {}
	for !*ready {
		// Polling is fine here: the flag is set right after start.
	}
	for processNext() {}
	for {
		select {
		case v := <-ch:
			return v
		default:
			work()
		}
	}
}

func processNext() bool { return false }

func work() {}
"#,
    );
}
