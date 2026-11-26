package p

func Map[T, U any](xs []T, f func(T) U) []U {
	out := make([]U, 0, len(xs))
	for _, x := range xs {
		out = append(out, f(x))
	}
	return out
}

func Sum[T Number](xs ...T) (total T) { return }

func use() {
	_ = Map[int, string](nil, strconv.Itoa)
	f := Sum[float64]
	var l List[List[int]]
	_ = Pair[string, int]{k: "a", v: 1}
}
