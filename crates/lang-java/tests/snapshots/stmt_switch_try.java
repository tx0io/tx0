class Switches {
    String describe(Object o, int day) {
        switch (day) {
            case 1:
            case 2:
                System.out.println("early");
                break;
            case 3, 4:
                break;
            default:
                return "other";
        }
        switch (o) {
            case null -> System.out.println("null");
            case Integer i when i > 0 -> System.out.println(i);
            case Point(int x, var y) when x == y -> {}
            case Box(Point(var x, _), _) -> {}
            case String _ -> throw new IllegalArgumentException();
            case int[] array -> {}
            default -> {}
        }
        int size = switch (o) {
            case String s -> s.length();
            case Collection<?> c -> {
                int n = c.size();
                yield n;
            }
            case null, default -> 0;
        };
        String name = switch (day) {
            case 1:
                yield "Monday";
            default: {
                yield "Other";
            }
        };
        return name + size;
    }

    void tries() throws IOException {
        try {
            run();
        } catch (IOException | RuntimeException e) {
            throw e;
        } catch (final Exception _) {
        } finally {
            close();
        }
        try (var in = open(); Reader reader = new StringReader(""); this.out; out) {
            in.read();
        }
        try (final @Ann BufferedReader r = open()) {}
    }

    void yields(int x) {
        int y = switch (x) {
            default -> {
                yield (x);
            }
        };
    }
}
