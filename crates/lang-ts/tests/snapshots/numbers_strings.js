n = [0, 123, 1.5, .5, 5., 1e10, 1E-5, 2e+3, 0x1F, 0X1f, 0o17, 0O17, 0b101, 0B1];
n = [1_000_000, 0.000_001, 1_0e1_0, 0xFF_FF];
n = [123n, 0x1Fn, 0b1n, 0o7n, 1_000n];
n = 1..toString() + 1.0.toFixed();
s = ['single', "double", "\n\t\r\b\f\v\0", '\x41A\u{1F600}', "\'", '\a'];
s = 'line \
continued';
s = `template \${not} \` \u{41}`;
s = tag`invalid escapes are fine when tagged: \unicode \xg`;
s = "separator   inside";
