package p

const Pi = 3.14159

const (
	A = iota
	B
	C, D int = iota * 2, iota * 3
)

var x int
var y, z = 1, "two"
var (
	buf   [64]byte
	ready chan struct{}
	err   error = nil
)
