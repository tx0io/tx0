package p

type Shape interface {
	Area() float64
	Scale(factor float64) (Shape, error)
	fmt.Stringer
	comparable
}

type Number interface {
	~int | ~int64 | float64
}

type Empty interface{}
