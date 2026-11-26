package p

func f() {
	select {
	case v := <-in:
		use(v)
	case v, ok := <-in:
		_, _ = v, ok
	case out <- 1:
	case <-done:
		return
	default:
	}
	select {}
}
