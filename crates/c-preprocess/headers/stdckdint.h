/* stdckdint.h of tx0, from C23 7.20: arithmetic that reports overflow. */

#ifndef __TX0_STDCKDINT_H
#define __TX0_STDCKDINT_H
#define ckd_add(result, a, b) __builtin_add_overflow(a, b, result)
#define ckd_sub(result, a, b) __builtin_sub_overflow(a, b, result)
#define ckd_mul(result, a, b) __builtin_mul_overflow(a, b, result)
#define __STDC_VERSION_STDCKDINT_H__ 202311L
#endif
