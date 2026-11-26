mod common;

use common::example;

#[test]
fn wrong_loop_variable() {
    example(
        "wrong-loop-variable",
        r#"package p

func f(grid [][]int, it interface{ Next() bool }, ch chan []int) {
	for i := 0; i < len(grid); i++ {
		for j := 0; j < len(grid); i++ { // want "the loop tests `j`, but `i++` steps another variable"
			grid[i][j] = 0
		}
		for j := 0; j < len(grid[i]); j++ {
		}
		for j := 0; j < len(grid[i]); i++ {
		}
	}
	n := 0
	for ok := true; ok; n++ { // want "the loop tests `ok`"
	}
	for ok := true; ok; n++ {
		ok = n < 10
	}
	for ok := true; ok; n++ {
		set(&ok)
	}
	for x := it; x.Next(); n++ {
	}
	for j := 0; j < n; n-- {
	}
	for j := 0; j < len(<-ch); n++ {
	}
}

func set(p *bool) { *p = false }
"#,
    );
}
