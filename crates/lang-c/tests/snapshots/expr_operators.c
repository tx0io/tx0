void operators(int a, int b, int *p, struct s *q)
{
	a = b + a * b - a / b % 2;
	a = b << 2 >> 1;
	a = a < b && b <= a || a > b && b >= a;
	a = a == b != 0;
	a = a & b | a ^ b;
	a += 1, b -= 2;
	a *= 2; a /= 2; a %= 2; a <<= 1; a >>= 1; a &= 1; a |= 1; a ^= 1;
	a = a ? b : a ? 1 : 2;
	a = -a + +b - ~a + !b;
	a = *p + p[1] + *&a;
	a++, ++a, a--, --a;
	a = q->field.member[0]->next;
	a = f(a, b)(1)[2];
	a = (a + b) * (a - b);
	a = 'x' + u'y' + U'z' + L'w' + u8'v';
	a = 0x1F + 017 + 0b101 + 10u + 7LL + 1'000'000;
	a = 1.5 + .5e3 + 0x1.8p3 + 1.0f + 2.0L;
}
