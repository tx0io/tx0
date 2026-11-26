//go:build linux && amd64

// Package p shows comments.
package p

/*
#include <stdio.h>
*/
import "C"

//go:noinline
//go:nosplit
func f() int {
	x := 1 // trailing
	/* inline */ return x
}

//export g
func g() {}

//line generated.go:10
var v = 1
