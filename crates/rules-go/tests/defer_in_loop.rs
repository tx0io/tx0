mod common;

use common::example;

#[test]
fn defer_in_loop() {
    example(
        "defer-in-loop",
        r#"package p

import (
	"os"
	"sync"
)

func process(paths []string, mu *sync.Mutex) error {
	for _, path := range paths {
		f, err := os.Open(path)
		if err != nil {
			return err
		}
		defer f.Close() // want "this `defer` runs when the function returns, not after each iteration"
	}
	for _, path := range paths {
		func() {
			f, _ := os.Open(path)
			defer f.Close()
		}()
	}
	for i := 0; i < len(paths); i++ {
		if paths[i] == "" {
			mu.Lock()
			defer mu.Unlock() // want "not after each iteration"
			continue
		}
		switch paths[i] {
		case "first":
			mu.Lock()
			defer mu.Unlock()
			return nil
		case "second":
			defer mu.Unlock() // want "not after each iteration"
			break
		}
	}
outer:
	for {
		select {
		default:
			defer mu.Unlock()
			break outer
		}
	}
	for _, path := range paths {
		f, err := os.Open(path)
		if err != nil {
			continue
		}
		defer f.Close()
		if path == "" {
			return nil
		} else {
			panic(path)
		}
	}
	for _, path := range paths {
		if path != "" {
			mu.Lock()
			defer mu.Unlock()
		}
		return nil
	}
	for _, path := range paths {
		if path != "" {
			defer mu.Unlock() // want "not after each iteration"
		}
		if path == "skip" {
			continue
		}
		return nil
	}
	defer mu.Unlock()
	return nil
}
"#,
    );
}
