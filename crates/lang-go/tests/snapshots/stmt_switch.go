package p

func f() {
	switch {
	case x > 0, x < -10:
		pos()
	default:
	}
	switch x := g(); x {
	case 1, 2, 3:
	case f(4):
	}
	switch x := y.(type) {
	case int, int64:
		use(x)
	case []string, map[string]int:
	case nil:
	case func(int) bool:
	default:
	}
	switch init(); v.(type) {
	}
	switch s {
	}
}
