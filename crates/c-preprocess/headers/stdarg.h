/* stdarg.h of tx0, from C17 7.16 and C23 7.16. A C library may define __need___va_list
   before including it to get only __gnuc_va_list, the type its own headers name. */

#ifndef __TX0_GNUC_VA_LIST
#define __TX0_GNUC_VA_LIST
typedef __builtin_va_list __gnuc_va_list;
#endif

#if !defined __need___va_list && !defined __TX0_STDARG_H
#define __TX0_STDARG_H
typedef __builtin_va_list va_list;
#if __STDC_VERSION__ > 201710L
#define va_start(ap, ...) __builtin_va_start(ap, 0)
#else
#define va_start(ap, last) __builtin_va_start(ap, last)
#endif
#define va_arg(ap, type) __builtin_va_arg(ap, type)
#define va_end(ap) __builtin_va_end(ap)
#if __STDC_VERSION__ >= 199901L || !defined __STRICT_ANSI__
#define va_copy(to, from) __builtin_va_copy(to, from)
#endif
#ifndef __STRICT_ANSI__
#define __va_copy(to, from) __builtin_va_copy(to, from)
#endif
#endif

#undef __need___va_list
