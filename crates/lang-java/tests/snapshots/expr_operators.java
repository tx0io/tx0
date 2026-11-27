class Operators {
    void all(int a, int b, boolean p, boolean q, Object o) {
        int x = a + b * 2 - (a - b) / 3 % 4;
        x = a << 2 | b >> 3 & a >>> 4 ^ ~b;
        p = a < b == b <= a != a > b;
        p = a >= b && p || !q;
        x = p ? a : q ? b : -a;
        x += 1; x -= 1; x *= 2; x /= 2; x %= 3;
        x &= 1; x |= 2; x ^= 3; x <<= 1; x >>= 1; x >>>= 1;
        x = a = b = 3;
        x = ++a + b++ - --a - b--;
        x = - -a + +b;
        p = o instanceof String;
        p = o instanceof final String s && !s.isEmpty();
        p = o instanceof Point(int px, int py) && px > py;
        p = o instanceof Map<?, ?> m;
        p = o instanceof @Ann String;
        String s = "a" + "b" + a + "c" + "d";
        long big = -9223372036854775808L;
        int min = -2147483648;
        x = (a) + b;
        x = (a) - b;
        boolean g = a < b > (b);
    }
}
