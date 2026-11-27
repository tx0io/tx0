#include <stdio.h>
#include "local.h"
#include_next <limits.h>
#include HEADER_MACRO
#define EMPTY
#define ANSWER 42
#define MAX(a, b) ((a) > (b) ? (a) : (b))
#define NOT_FUNCTION (x)
#define VARIADIC(format, ...) printf(format __VA_OPT__(,) __VA_ARGS__)
#define STRINGIFY(x) #x
#define CONCAT(a, b) a ## b
#define LONG_MACRO(x) \
	do { \
		(x)++; \
	} while (0)
#undef EMPTY
#pragma once
#pragma GCC diagnostic ignored "-Wunused"
#line 10 "file.c"
# 20 "other.c" 2
#error stop here, don't continue
#warning this is a warning
#embed "data.bin" limit(4)
#ident "version"
#
_Pragma("GCC poison old")
int main(void)
{
#define LOCAL 1
	int x = LOCAL
#ifdef EXTRA
		+ 1
#endif
		;
	return MAX(x, ANSWER);
}
