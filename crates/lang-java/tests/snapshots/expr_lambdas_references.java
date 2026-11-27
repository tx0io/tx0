class Lambdas {
    void all() {
        Runnable r = () -> {};
        Runnable s = () -> System.out.println();
        Function<String, Integer> f = x -> x.length();
        Function<String, Integer> g = (x) -> x.length();
        BinaryOperator<Integer> add = (x, y) -> x + y;
        BinaryOperator<Integer> typed = (Integer x, Integer y) -> { return x + y; };
        BinaryOperator<Integer> inferred = (var x, var y) -> x * y;
        BiConsumer<String, Integer> unnamed = (_, _) -> {};
        Consumer<int[]> arrays = (int[] a) -> {};
        Consumer<String[]> varargs = (final String... names) -> {};
        Function<Integer, Function<Integer, Integer>> curried = a -> b -> a + b;
        Runnable cast = (Runnable & Serializable) () -> {};
        Supplier<Supplier<String>> nested = () -> () -> "x";
        Function<String, String> m1 = String::trim;
        Supplier<List<String>> m2 = ArrayList::new;
        Supplier<List<String>> m3 = ArrayList<String>::new;
        Function<Integer, int[]> m4 = int[]::new;
        Function<Integer, String[][]> m5 = String[][]::new;
        Supplier<String> m6 = super::toString;
        Supplier<String> m7 = this::<String>generic;
        Function<Map.Entry<String, Integer>, String> m8 = Map.Entry<String, Integer>::getKey;
        Supplier<String> m9 = Outer.super::toString;
        Supplier<String> m10 = "abc"::trim;
        Comparator<String> c = Comparator.comparing(String::length).thenComparing(x -> x);
        process(x -> x, (a, b) -> a, () -> null);
    }
}
