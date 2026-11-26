package p

var (
	a *int
	b []string
	c [3]float64
	d map[string][]int
	e chan int
	f chan<- int
	g <-chan int
	h chan<- chan int
	i chan (<-chan int)
	j func(int, ...string) (bool, error)
	k struct{ x, y int }
	l interface{ M() }
	m (int)
	n pkg.Type
	o pkg.List[int, string]
	p [][]*map[int]chan struct{}
)
