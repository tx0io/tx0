#ifndef CONFIG_H
#define CONFIG_H

#ifdef __cplusplus
extern "C" {
#endif

#if 0
this text is ' not C at all {
#endif

#if defined(USE_LONG)
typedef long word;
#elif defined(USE_INT)
typedef int word;
#else
typedef short word;
#endif

#ifdef WINDOWS
int open_file(const wchar_t *name)
#else
int open_file(const char *name)
#endif
{
#if VERBOSE
	if (name) {
#else
	if (name && *name) {
#endif
		return 1;
	}
	return 0;
}

enum level {
	LOW,
#ifdef HIGH_LEVELS
	HIGH,
	HIGHER,
#endif
	LAST
};

#if 1
int kept;
#else
int dropped;
#endif

#ifdef FIRST
int first;
#elifdef SECOND
int second;
#elifndef THIRD
int third;
#endif

#ifdef __cplusplus
}
#endif

#endif /* CONFIG_H */
