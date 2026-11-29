/* stdbit.h of tx0, from C23 7.18: bit and byte utilities. A C library that has its own
   stdbit.h is used instead; otherwise this one declares the functions and the
   type-generic macros. */

#ifndef __TX0_STDBIT_H
#define __TX0_STDBIT_H

#if __has_include_next(<stdbit.h>)
#include_next <stdbit.h>
#else

#define __STDC_VERSION_STDBIT_H__ 202311L
#define __STDC_ENDIAN_LITTLE__ __ORDER_LITTLE_ENDIAN__
#define __STDC_ENDIAN_BIG__ __ORDER_BIG_ENDIAN__
#define __STDC_ENDIAN_NATIVE__ __BYTE_ORDER__

#define __TX0_STDBIT_FIVE(result, name) \
  result name##_uc(unsigned char value); \
  result name##_us(unsigned short value); \
  result name##_ui(unsigned int value); \
  result name##_ul(unsigned long value); \
  result name##_ull(unsigned long long value);

__TX0_STDBIT_FIVE(unsigned int, stdc_leading_zeros)
__TX0_STDBIT_FIVE(unsigned int, stdc_leading_ones)
__TX0_STDBIT_FIVE(unsigned int, stdc_trailing_zeros)
__TX0_STDBIT_FIVE(unsigned int, stdc_trailing_ones)
__TX0_STDBIT_FIVE(unsigned int, stdc_first_leading_zero)
__TX0_STDBIT_FIVE(unsigned int, stdc_first_leading_one)
__TX0_STDBIT_FIVE(unsigned int, stdc_first_trailing_zero)
__TX0_STDBIT_FIVE(unsigned int, stdc_first_trailing_one)
__TX0_STDBIT_FIVE(unsigned int, stdc_count_zeros)
__TX0_STDBIT_FIVE(unsigned int, stdc_count_ones)
__TX0_STDBIT_FIVE(_Bool, stdc_has_single_bit)
__TX0_STDBIT_FIVE(unsigned int, stdc_bit_width)

unsigned char stdc_bit_floor_uc(unsigned char value);
unsigned short stdc_bit_floor_us(unsigned short value);
unsigned int stdc_bit_floor_ui(unsigned int value);
unsigned long stdc_bit_floor_ul(unsigned long value);
unsigned long long stdc_bit_floor_ull(unsigned long long value);
unsigned char stdc_bit_ceil_uc(unsigned char value);
unsigned short stdc_bit_ceil_us(unsigned short value);
unsigned int stdc_bit_ceil_ui(unsigned int value);
unsigned long stdc_bit_ceil_ul(unsigned long value);
unsigned long long stdc_bit_ceil_ull(unsigned long long value);

#undef __TX0_STDBIT_FIVE

#define __TX0_STDBIT_GENERIC(name, value) \
  _Generic((value), \
    unsigned char: name##_uc, \
    unsigned short: name##_us, \
    unsigned int: name##_ui, \
    unsigned long: name##_ul, \
    unsigned long long: name##_ull)(value)

#define stdc_leading_zeros(value) __TX0_STDBIT_GENERIC(stdc_leading_zeros, value)
#define stdc_leading_ones(value) __TX0_STDBIT_GENERIC(stdc_leading_ones, value)
#define stdc_trailing_zeros(value) __TX0_STDBIT_GENERIC(stdc_trailing_zeros, value)
#define stdc_trailing_ones(value) __TX0_STDBIT_GENERIC(stdc_trailing_ones, value)
#define stdc_first_leading_zero(value) __TX0_STDBIT_GENERIC(stdc_first_leading_zero, value)
#define stdc_first_leading_one(value) __TX0_STDBIT_GENERIC(stdc_first_leading_one, value)
#define stdc_first_trailing_zero(value) __TX0_STDBIT_GENERIC(stdc_first_trailing_zero, value)
#define stdc_first_trailing_one(value) __TX0_STDBIT_GENERIC(stdc_first_trailing_one, value)
#define stdc_count_zeros(value) __TX0_STDBIT_GENERIC(stdc_count_zeros, value)
#define stdc_count_ones(value) __TX0_STDBIT_GENERIC(stdc_count_ones, value)
#define stdc_has_single_bit(value) __TX0_STDBIT_GENERIC(stdc_has_single_bit, value)
#define stdc_bit_width(value) __TX0_STDBIT_GENERIC(stdc_bit_width, value)
#define stdc_bit_floor(value) __TX0_STDBIT_GENERIC(stdc_bit_floor, value)
#define stdc_bit_ceil(value) __TX0_STDBIT_GENERIC(stdc_bit_ceil, value)

#endif
#endif
