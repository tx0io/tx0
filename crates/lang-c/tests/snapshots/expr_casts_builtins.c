typedef int my_int;
struct s { int a; int b[4]; };

void casts(void *p, long n)
{
	int a = (int)n;
	char *c = (char *)p;
	my_int m = (my_int)(n + 1);
	size_t z = (size_t)-1;
	const unsigned char *u = (const unsigned char *)p;
	struct s *sp = (struct s *)p;
	int *ip = (int[]){ 1, 2, 3 };
	struct s v = (struct s){ .a = 1 };
	a = (unknown_type)p;
	a = (call)(n);
	a = (a) - 1;
	a = sizeof(int) + sizeof a + sizeof(struct s) + sizeof(my_int) + sizeof(n);
	a = alignof(long) + _Alignof(double) + __alignof__(n);
	a = _Generic(n, int: 1, long: 2, default: 3);
	a = __builtin_offsetof(struct s, b[2]);
	a = __builtin_types_compatible_p(int, my_int);
	n = __builtin_va_arg(*(__builtin_va_list *)p, long);
	a = (int)(long)(char)n;
	void (*fn)(void) = (void (*)(void))p;
}
