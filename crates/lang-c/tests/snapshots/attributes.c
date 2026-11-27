__attribute__((noreturn)) void stop(void);
void log_message(const char *format, ...) __attribute__((format(printf, 1, 2)));
int aligned __attribute__((aligned(16), section(".data")));
[[nodiscard]] int compute(void);
[[deprecated("use other"), gnu::always_inline]] static inline int old(void) { return 0; }
struct [[gnu::packed]] wire { char c; };
int fallthrough(int x)
{
	switch (x) {
	case 1:
		x++;
		[[fallthrough]];
	case 2:
		break;
	}
	return x;
}
__declspec(dllexport) int exported;
void attributed_params(int a __attribute__((unused)), char *b [[maybe_unused]]);
enum flags { OLD __attribute__((deprecated)) = 1, NEW };
