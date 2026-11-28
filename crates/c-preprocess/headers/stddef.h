/* stddef.h of tx0, from C17 7.19 and C23 7.21. The types come from the macros the
   toolchain profile predefines. A C library may define __need_size_t and the like before
   including this header to get only those names; then only they are defined. */

#if defined __need_size_t || defined __need_ptrdiff_t || defined __need_wchar_t \
    || defined __need_wint_t || defined __need_NULL || defined __need_max_align_t
#define __TX0_STDDEF_SOME
#endif

#if !defined __TX0_STDDEF_SOME || defined __need_size_t
#ifndef __TX0_SIZE_T
#define __TX0_SIZE_T
typedef __SIZE_TYPE__ size_t;
#endif
#endif

#if !defined __TX0_STDDEF_SOME || defined __need_ptrdiff_t
#ifndef __TX0_PTRDIFF_T
#define __TX0_PTRDIFF_T
typedef __PTRDIFF_TYPE__ ptrdiff_t;
#endif
#endif

#if !defined __TX0_STDDEF_SOME || defined __need_wchar_t
#ifndef __TX0_WCHAR_T
#define __TX0_WCHAR_T
typedef __WCHAR_TYPE__ wchar_t;
#endif
#endif

#if defined __need_wint_t
#ifndef __TX0_WINT_T
#define __TX0_WINT_T
typedef __WINT_TYPE__ wint_t;
#endif
#endif

#if !defined __TX0_STDDEF_SOME || defined __need_NULL
#undef NULL
#define NULL ((void *)0)
#endif

#if (!defined __TX0_STDDEF_SOME || defined __need_max_align_t) && __STDC_VERSION__ >= 201112L
#ifndef __TX0_MAX_ALIGN_T
#define __TX0_MAX_ALIGN_T
typedef struct {
  long long __tx0_long_long;
  long double __tx0_long_double;
} max_align_t;
#endif
#endif

#if !defined __TX0_STDDEF_SOME && !defined __TX0_STDDEF_H
#define __TX0_STDDEF_H
#define offsetof(type, member) __builtin_offsetof(type, member)
#if __STDC_VERSION__ > 201710L
typedef typeof(nullptr) nullptr_t;
#define unreachable() __builtin_unreachable()
#define __STDC_VERSION_STDDEF_H__ 202311L
#endif
#endif

#undef __TX0_STDDEF_SOME
#undef __need_size_t
#undef __need_ptrdiff_t
#undef __need_wchar_t
#undef __need_wint_t
#undef __need_NULL
#undef __need_max_align_t
