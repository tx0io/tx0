package p

func f() (int, error) {
	go work()
	defer close(ch)
	{
		nested()
	}
outer:
	for {
		for {
			if done {
				break outer
			}
			continue outer
		}
	}
	goto end
end:
	return 0, nil
}

func g() {
	switch x {
	case 1:
		fallthrough
	case 2:
	}
	return
}

func h() {
empty:
}
