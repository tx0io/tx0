package p

func f() {
	x := 1
	a, b := f()
	x = 2
	a, b = b, a
	x += 1
	x -= 1
	x *= 2
	x /= 2
	x %= 3
	x &= 1
	x |= 2
	x ^= 3
	x <<= 1
	x >>= 1
	x &^= 4
	x++
	x--
	ch <- x
	f(x)
	<-ch
	m[k], ok = v, true
	*p = 3
}
