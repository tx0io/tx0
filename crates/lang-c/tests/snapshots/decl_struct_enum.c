struct point {
	int x, y;
	unsigned flags : 3;
	unsigned : 0;
	struct point *next;
	union {
		int i;
		float f;
	};
	char name[];
};

typedef struct node {
	struct node *left, *right;
} node_t;

union value { long l; double d; } v, *pv;

enum color { RED, GREEN = 2, BLUE, };
enum : unsigned char { SMALL = 1 } small;
enum mode;
struct forward;
struct __attribute__((packed)) packed { char c; int i; };
struct with_assert {
	int a;
	_Static_assert(sizeof(int) == 4, "");
};
