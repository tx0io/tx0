package com.example.shapes;

import java.util.List;
import java.util.*;
import static java.lang.Math.max;
import static java.util.Map.*;

/** A shape. */
public abstract sealed class Shape permits Circle, Square, Shape.Other {
    protected static final double EPSILON = 1e-9, LIMIT[] = {1, 2};
    private transient volatile int hash;

    protected Shape() {}

    public abstract double area();

    @Override
    public String toString() {
        return getClass().getSimpleName() + "[" + area() + "]";
    }

    static {
        System.loadLibrary("shapes");
    }

    {
        hash = 0;
    }

    ;

    public static non-sealed class Other extends Shape {
        public double area() { return 0; }
    }
}

final class Circle extends Shape implements Comparable<Circle>, java.io.Serializable {
    private final double radius;

    Circle(double radius) throws IllegalArgumentException {
        if (radius < 0) {
            throw new IllegalArgumentException();
        }
        super();
        this.radius = radius;
    }

    public double area() { return Math.PI * radius * radius; }

    public int compareTo(Circle other) { return Double.compare(area(), other.area()); }

    synchronized native void draw(int x, int y);

    strictfp double scaled(final double factor, double... more) { return radius * factor; }

    int[] dims()[] { return null; }

    void receiver(@Ann Circle this, int x) {}

    class Inner {
        Inner(Circle Circle.this) {}
    }
}

final class Square extends Shape {
    public double area() { return 1; }
}
