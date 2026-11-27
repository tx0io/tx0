int gnu(int x)
{
	__label__ retry;
	int y = ({ int t = x * 2; t + 1; });
	void *target = &&retry;
retry:
	switch (x) {
	case 1 ... 3:
		break;
	case 'a' ... 'z':
		goto *target;
	}
	asm("nop");
	__asm__ __volatile__("mov %1, %0" : "=r"(y) : "r"(x) : "memory", "cc");
	asm volatile goto("jmp %l[done]" : : [value] "r"(x) : : done);
	asm inline("" ::: "memory");
done:
	y = x ?: 1;
	y = __extension__ (x + 1);
	__real__ y;
	int nested(int z) { return z + x; }
	return nested(y);
}

__asm__(".globl marker");
