class Primary<T> extends Base {
    Object all(Object o, int[] array) {
        Object[] values = {
            42, 0x1F, 0b1010, 017, 1_000L, 1.5, .5, 1e10, 2f, 0x1.8p3, 'c', '\n', "s", """
                text block
                """, true, false, null,
        };
        Class<?>[] classes = {int.class, int[][].class, String.class, java.util.List.class, void.class, T[].class};
        this.field = super.field;
        Primary.this.field = Primary.super.method();
        o = array[0] + array.length;
        o = new int[3][4][];
        o = new String[] {"a", "b"};
        o = new int[][] {{1}, {2, 3}};
        o = new java.util.ArrayList<>(10);
        o = new <String>Generic<Integer>("x") {
            @Override public String toString() { return ""; }
        };
        o = outer.new Inner<>();
        o = this.<String>convert(o);
        o = java.util.Collections.<String>emptyList().size();
        o = method().field.other().last;
        o = ((Object) o).hashCode();
        o = (String) (Object) o;
        o = (int) +1;
        o = (Comparable<String> & java.io.Serializable) o;
        o = (int[]) o;
        o = (List<String>) o;
        return o;
    }

    Primary() {
        <String>this(null);
    }

    Primary(Object o) {
        outer.super(o);
    }
}
