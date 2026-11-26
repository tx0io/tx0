package p

var literals = []any{
	42, 0755, 0o755, 0b1010, 0xFF, 1_000_000,
	3.14, .5, 1., 1e9, 6.02e+23, 0x1p-2, 0x1.8p1,
	2i, 1.5i, 0x1p4i,
	'a', '\n', '\'', '\x41', 'é', '\U0001F600', '\101', '本',
	"", "hello\tworld\n", "\"quoted\"", "日本語",
	`raw
string with \n`,
}
