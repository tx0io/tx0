mod common;

use common::example;

#[test]
fn goroutine_range_never_closed() {
    example(
        "goroutine-range-never-closed",
        r#"
package work

func leaks(batch []int) {
	jobs := make(chan int)
	go func() { // want "this goroutine ranges over `jobs`, which is never closed"
		for j := range jobs {
			_ = j
		}
	}()
	for _, j := range batch {
		jobs <- j
	}
}

func closes(batch []int) {
	jobs := make(chan int, 4)
	go func() {
		for j := range jobs {
			_ = j
		}
	}()
	defer close(jobs)
	for _, j := range batch {
		jobs <- j
	}
}

func handsOver(batch []int) chan int {
	jobs := make(chan int)
	go func() {
		for j := range jobs {
			_ = j
		}
	}()
	jobs <- batch[0]
	return jobs
}

func forever(next func() int) {
	jobs := make(chan int)
	go func() {
		for j := range jobs {
			_ = j
		}
	}()
	for {
		jobs <- next()
	}
}

func main() {
	jobs := make(chan int)
	go func() {
		for j := range jobs {
			_ = j
		}
	}()
	jobs <- 1
}
"#,
    );
}
