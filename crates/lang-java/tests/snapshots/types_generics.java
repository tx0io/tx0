class Generics<K extends Comparable<? super K>, V, E extends Exception & Serializable> {
    Map<K, List<Map<String, V>>> nested;
    Map<String, List<List<String>>> closing;
    List<?> wildcard;
    List<? extends Number> upper;
    List<? super Integer> lower;
    Outer<String>.Inner<Integer> qualified;
    int[][] matrix;
    List<int[]>[] arrays;
    java.util.Map.Entry<K, V> entry;

    <T extends K> T pick(Class<T> type, Map<? extends T, ? super V> map) throws E {
        List<List<Integer>> deep = new ArrayList<List<Integer>>();
        boolean less = a < b;
        boolean both = a < b && c > d;
        int shifted = x >> 2 >>> 3;
        boolean compare = a >= b;
        return null;
    }
}
