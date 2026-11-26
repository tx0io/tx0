package p

type Point struct {
	X, Y float64
	name string `json:"name,omitempty"`
	io.Reader
	*Node
	List[int]
	buf  [4]byte
	data []T
	_    struct{}
}
