#endif
int a;
#else
int b;
#if X
int c;
#else
int d;
#elif Y
int e;
#endif
#ifdef UNTERMINATED
int f;
char *s = "unterminated;
char c = '';
/* unterminated comment
