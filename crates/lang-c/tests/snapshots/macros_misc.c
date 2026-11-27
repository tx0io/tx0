SQLITE_API int sqlite_open(const char *name);
SQLITE_PRIVATE sqlite3_int64 sqlite_count;
PyAPI_FUNC(PyObject *) make_object(void);
PyAPI_DATA(int) object_count;
STACK_OF(X509) *chain;

typedef struct {
	PyObject_HEAD
	int value;
} Thing;

static PyMethodDef methods[] = {
	THING_GET_METHODDEF
	THING_SET_METHODDEF
	{NULL, NULL}
};

int use(void)
{
	Py_BEGIN_ALLOW_THREADS
	work();
	Py_END_ALLOW_THREADS
	printf("%" PRIu64 " items\n", total);
	TESTONLY(int checked = 0);
	CMP(a, <, b);
	if likely(ready) {
		go();
	}
	SEH_TRY {
		risky();
	}
	return EMPTY_ARG(1, , 2);
}
