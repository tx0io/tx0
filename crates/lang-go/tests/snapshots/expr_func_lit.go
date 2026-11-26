package p

var handler = func(w http.ResponseWriter, r *http.Request) {
	w.WriteHeader(200)
}

func f() {
	defer func() {
		if r := recover(); r != nil {
			log(r)
		}
	}()
	go func(n int) { work(n) }(1)
	add := func(a, b int) int { return a + b }
	_ = add
}
