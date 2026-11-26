package p

func f() {
	_ = a.b.c
	_ = a[i]
	_ = a[i:j]
	_ = a[:j]
	_ = a[i:]
	_ = a[:]
	_ = a[i:j:k]
	_ = a[:j:k]
	_ = f(x, y)
	_ = f(xs...)
	_ = f(a, b,
		c,
	)
	_ = x.(T)
	_ = x.(*pkg.T)
	_ = obj.Method(1).Field[2]()
	_ = (*T).Method
	_ = T.Method
}
