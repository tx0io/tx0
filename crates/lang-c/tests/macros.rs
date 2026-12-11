//! Macro uses without their definitions, and names that may be types: the shapes common
//! in real code parse without errors, as what they most likely are.

mod support;

use support::check_clean;
use tx0_c::C;
use tx0_c::kind::*;
use tx0_syntax::{SyntaxKind, SyntaxTree};

fn kinds_of(tree: &SyntaxTree, kind: SyntaxKind) -> Vec<String> {
    tree.root()
        .descendants()
        .filter(|node| node.kind() == kind)
        .map(|node| String::from_utf8_lossy(node.text()).into_owned())
        .collect()
}

fn top(tree: &SyntaxTree) -> Vec<&'static str> {
    tree.root().children().map(|node| C.kind_name(node.kind())).collect()
}

#[test]
fn attribute_macros_among_specifiers() {
    let tree = check_clean(
        "static int __init setup(void) { return 0; }\nvoid __user *p;\nint __must_check f(void);\nSQLITE_API int g(void);\n\
         static __printf(1, 2) void log(const char *f, ...);\nunsigned long flags __read_mostly;\n\
         static void notrace __cold h(void);\n",
    );
    assert_eq!(
        kinds_of(&tree, MACRO_SPECIFIER),
        [
            "__init",
            "__user",
            "__must_check",
            "SQLITE_API",
            "__printf(1, 2)",
            "__read_mostly",
            "notrace",
            "__cold"
        ]
    );
    assert_eq!(top(&tree)[0], "FUNCTION_DEF");
}

#[test]
fn macros_after_declarators_and_in_pointers() {
    let tree = check_clean(
        "int f(struct s *x)\n\t__acquires(&x->lock)\n{\n\treturn 0;\n}\nchar __user * __user *pp;\n\
         struct mount * __aligned(1) *mp;\nvoid *area __guarded_by(&lock);\nconst struct cred *cred, __rcu **pcred;\n",
    );
    assert_eq!(
        kinds_of(&tree, MACRO_SPECIFIER),
        ["__acquires(&x->lock)", "__user", "__user", "__aligned(1)", "__guarded_by(&lock)", "__rcu"]
    );
}

#[test]
fn macros_that_make_types() {
    let tree =
        check_clean("STACK_OF(X509) *chain;\nPyAPI_DATA(int) count;\nPyAPI_FUNC(char *) name(void);\n");
    assert_eq!(kinds_of(&tree, MACRO_SPECIFIER), ["STACK_OF(X509)", "PyAPI_DATA(int)", "PyAPI_FUNC(char *)"]);
}

#[test]
fn macro_invocations_at_the_top_level() {
    let tree = check_clean(
        "EXPORT_SYMBOL(f);\nMODULE_LICENSE(\"GPL\");\nDEFINE_X(a, 1)\nint after;\nDECLARE_VM_PROT\nstatic int x;\n\
         _Pragma(\"once\")\nstatic LIST_HEAD(list);\n",
    );
    assert_eq!(
        top(&tree),
        [
            "MACRO_INVOCATION",
            "MACRO_INVOCATION",
            "MACRO_INVOCATION",
            "DECLARATION",
            "MACRO_INVOCATION",
            "DECLARATION",
            "MACRO_INVOCATION",
            "DECLARATION"
        ]
    );
}

#[test]
fn macros_with_bodies_are_definitions() {
    let tree = check_clean("SYSCALL_DEFINE2(name, int, a, char __user *, b)\n{\n\treturn 0;\n}\n");
    assert_eq!(top(&tree), ["FUNCTION_DEF"]);
    let tree =
        check_clean("static DECLARE_WORK(work, &handler);\nstatic DEFINE_HASHTABLE(table, ilog2(64));\n");
    assert_eq!(kinds_of(&tree, MACRO_ARG), ["&handler", "ilog2(64)"]);
}

#[test]
fn loop_macros_and_statement_macros() {
    let tree = check_clean(
        "void f(void)\n{\n\tlist_for_each_entry(p, head, node) {\n\t\tp->x = 0;\n\t}\n\tfor_each_cpu(c, mask)\n\t\tcount++;\n\
         \tfor_each_node(n, nodes)\n\t\t(void) g(n);\n\tBEGIN_THREADS\n\twork();\n\tEND_THREADS\n\tSEH_TRY {\n\t\tx();\n\t}\n\
         \tLIST(X)\n}\n",
    );
    assert_eq!(kinds_of(&tree, MACRO_STMT).len(), 7);
    let tree = check_clean(
        "void f(void)\n{\n\tdo {\n\t\tx++;\n\t} while_each_thread(g, t);\n\tif likely(x) {\n\t}\n}\n",
    );
    assert_eq!(kinds_of(&tree, DO_STMT).len(), 1);
}

#[test]
fn macro_arguments_of_any_shape() {
    let tree = check_clean(
        "void f(void)\n{\n\tCMP(a, <, b);\n\tEMPTY(1, , 2);\n\tTESTONLY(int x = 0);\n\tD2(struct node *this);\n\
         \tFUNCTION(typeof, 1);\n\tDO({ x++; });\n}\n",
    );
    assert_eq!(kinds_of(&tree, MACRO_ARG), ["<", "", "int x = 0", "struct node *this", "typeof", "{ x++; }"]);
    let tree =
        check_clean("void f(void) { x = container_of(p, struct node, list); y = va_arg(ap, char *); }");
    assert_eq!(kinds_of(&tree, TYPE_NAME), ["struct node", "char *"]);
}

/// `true`, `false` and a compound literal are expressions, not tokens of a macro argument
/// (raylib's `DrawText(x, true)`, `f((Vector2){ 0, 0 })`).
#[test]
fn literals_and_compound_literals_are_expressions() {
    let tree =
        check_clean("void f(int *x)\n{\n\tw(x, true);\n\tw(false);\n\tw(nullptr, (struct s){ 0, 1 });\n}\n");
    assert_eq!(kinds_of(&tree, MACRO_ARG), Vec::<String>::new());
    assert_eq!(kinds_of(&tree, COMPOUND_LITERAL), ["(struct s){ 0, 1 }"]);
}

#[test]
fn strings_made_by_macros() {
    let tree = check_clean(
        "void f(void)\n{\n\tprintk(KERN_ERR \"x\\n\");\n\tprintf(\"%\" PRIu64 \"\\n\", n);\n\
         \ts = __stringify(X) \"\\n\";\n\ts = \"*\" __stringify(Y);\n}\n",
    );
    assert_eq!(kinds_of(&tree, STRING_CONCAT).len(), 4);
}

#[test]
fn fields_and_items_made_by_macros() {
    let tree = check_clean(
        "struct s {\n\tPyObject_HEAD\n\tint value;\n\tDECLARE_BITMAP(bits, 64);\n\tFIELDS\n};\n\
         static methods m[] = {\n\tA_METHODDEF\n\tB_METHODDEF\n\t{NULL, NULL}\n};\nenum e {\n\tENTRY(a)\n\tENTRY(b)\n};\n",
    );
    assert_eq!(kinds_of(&tree, MACRO_INVOCATION), ["PyObject_HEAD", "DECLARE_BITMAP(bits, 64);", "FIELDS"]);
}

#[test]
fn names_declared_as_types_are_types() {
    let tree = check_clean("typedef int T;\nvoid f(int a)\n{\n\tT * x;\n\ta = (T)(a);\n\ta = (T)-a;\n}\n");
    assert_eq!(kinds_of(&tree, CAST_EXPR).len(), 2);
    assert_eq!(kinds_of(&tree, DECLARATION).len(), 2);
}

#[test]
fn shapes_decide_for_unknown_names() {
    let tree = check_clean(
        "void f(int a, int b)\n{\n\tunknown * x;\n\tunknown y;\n\tunknown *z = 0;\n\ta * b + 1;\n\
         \ta = (unknown)b;\n\ta = (f)(b);\n\ta = (b) - 1;\n\ta = (uint32_t)(b);\n\ta = (unknown *)b;\n}\n",
    );
    assert_eq!(kinds_of(&tree, DECLARATION).len(), 3);
    assert_eq!(kinds_of(&tree, CAST_EXPR), ["(unknown)b", "(uint32_t)(b)", "(unknown *)b"]);
}
