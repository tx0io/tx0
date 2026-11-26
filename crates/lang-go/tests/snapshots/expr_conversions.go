package p

func f() {
	_ = []byte("text")
	_ = string(rune(65))
	_ = (*T)(p)
	_ = (<-chan int)(ch)
	_ = <-chan int(ch)
	_ = func()(f)
	_ = map[string]int(m)
	_ = interface{}(x)
	_ = make(chan<- int, 1)
	_ = new(struct{ a int })
}
