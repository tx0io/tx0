package p

func (p Point) Dist() float64 { return math.Hypot(p.X, p.Y) }

func (p *Point) Scale(f float64) {
	p.X *= f
	p.Y *= f
}

func (*Point) Kind() string { return "point" }

func (Point) Zero() Point { return Point{} }
