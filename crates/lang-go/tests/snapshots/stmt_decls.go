package p

func f() {
	var x int
	var (
		a = 1
		b string
	)
	const limit = 10
	type local struct{ v int }
	type pair[T any] [2]T
	_ = local{x}
}
