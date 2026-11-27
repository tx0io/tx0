record Point(int x, int y) implements Comparable<Point> {
    static final Point ORIGIN = new Point(0, 0);

    Point {
        if (x < 0) throw new IllegalArgumentException();
    }

    Point(int both) {
        this(both, both);
    }

    public int compareTo(Point other) { return Integer.compare(x, other.x); }

    record Nested<T extends Comparable<T>>(T value, @Deprecated String... labels) {}
}

enum Planet implements Supplier<Double> {
    MERCURY(3.303e+23, 2.4397e6),
    EARTH(5.976e+24, 6.37814e6) {
        @Override
        public Double get() { return 1.0; }
    },
    @Deprecated PLUTO(1.0, 1.0),
    ;

    private final double mass, radius;

    Planet(double mass, double radius) {
        this.mass = mass;
        this.radius = radius;
    }

    public Double get() { return mass / radius; }
}

enum Empty {}

enum Trailing { A, B, }

enum OnlySemicolon { ; static int x; }
