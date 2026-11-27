class Control {
    void run(int[] values, List<String> names) throws Exception {
        int i = 0, j, k[] = {1};
        final var total = 0L;
        int _ = compute();
        ;
        if (i > 0) i--;
        else if (i < 0) { i++; }
        else return;
        while (i < 10) i += 2;
        do { i--; } while (i > 0);
        for (int a = 0, b = 1; a < b; a++, b--) continue;
        for (i = 0, j = 1; ; ) break;
        for (;;) {}
        for (String name : names) System.out.println(name);
        for (final @Ann var value : values) {}
        outer:
        for (int x : values) {
            inner: while (true) { break outer; }
            continue outer;
        }
        assert i == 0;
        assert i >= 0 : "negative " + i;
        synchronized (this) { notifyAll(); }
        throw new IllegalStateException("done");
    }

    int ret() { return 1; }

    void locals() {
        class Local {}
        record LocalRecord(int x) {}
        enum LocalEnum { A }
        interface LocalInterface {}
        abstract class Abstract {}
        final class Final {}
        @Ann class Annotated {}
        List<Map<String, int[]>>[] typed = null;
        a.b.C<D>.E local = null;
        int[][] grid = new int[2][];
        yield = 1;
        record = 2;
        var var = 3;
    }
}
