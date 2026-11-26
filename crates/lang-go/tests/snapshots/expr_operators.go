package p

func f() {
	_ = a || b && c == d
	_ = a + b*c - d/e%f
	_ = a<<1 | b>>2 ^ c&^d & e
	_ = x < y && y <= z || z > w && w >= v && v != u
	_ = -x + +y - ^z
	_ = !ok && *p == &v
	_ = <-ch
	_ = (a + b) * c
	_ = 1 + 2 + 3 + 4
}
