/* stdalign.h of tx0, from C17 7.15. In C23 alignas and alignof are keywords. */

#ifndef __TX0_STDALIGN_H
#define __TX0_STDALIGN_H
#if __STDC_VERSION__ <= 201710L
#define alignas _Alignas
#define alignof _Alignof
#endif
#define __alignas_is_defined 1
#define __alignof_is_defined 1
#endif
