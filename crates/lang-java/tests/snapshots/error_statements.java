class Statements {
    void run() {
        a + 1;
        x;
        if (x) int y = 1;
        else { }
        else { }
        catch (Exception e) {}
        try { }
        case 1:
        switch (x) { int y; case 1 -> return; }
        yield(1);
        var a = 1, b = 2;
        var[] arrays = null;
        int _;
        static int z;
    }

    int field
    if (x) {}
}

sealed class Local {
    void f() {
        sealed class Nested {}
    }
}

class Permits permits A {}

record R(int x) {
    int y;
    {}
}

interface I {
    int CONSTANT;
    {}
}

enum E<T> { A }
