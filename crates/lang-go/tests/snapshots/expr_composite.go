package p

var (
	a = Point{1, 2}
	b = Point{X: 1, Y: 2}
	c = []Point{{1, 2}, {X: 3}}
	d = map[string][]int{"a": {1, 2}, "b": nil}
	e = [...]string{0: "zero", 5: "five"}
	f = &Node{next: &Node{}}
	g = pkg.Config{Name: "x"}
	h = List[int]{val: 1}
	i = struct{ a, b int }{1, 2}
	j = [][]int{
		{1},
		{2, 3},
	}
	k = map[Point]string{{1, 2}: "p"}
)
