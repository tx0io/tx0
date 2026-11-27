/*
 * Copyright (c) the authors.
 */
package com.example.orders;

import java.time.Duration;
import java.time.Instant;
import java.util.ArrayList;
import java.util.List;
import java.util.Map;
import java.util.Objects;
import java.util.Optional;
import java.util.concurrent.ConcurrentHashMap;
import java.util.function.Predicate;
import java.util.stream.Collectors;

/**
 * Keeps orders in memory and answers questions about them.
 *
 * @param <K> the type of order keys
 */
public final class OrderService<K extends Comparable<K>> implements AutoCloseable {

    private static final Duration DEFAULT_TIMEOUT = Duration.ofSeconds(30);
    private static final int MAX_RETRIES = 3;

    private final Map<K, Order> orders = new ConcurrentHashMap<>();
    private final List<Listener> listeners = new ArrayList<>();
    private volatile boolean closed;

    public sealed interface Event permits Created, Cancelled, Shipped {}

    public record Created(Order order, Instant at) implements Event {}

    public record Cancelled(Order order, String reason) implements Event {
        public Cancelled {
            Objects.requireNonNull(reason, "reason");
        }
    }

    public record Shipped(Order order, String carrier, Duration took) implements Event {}

    @FunctionalInterface
    public interface Listener {
        void on(Event event);
    }

    public enum Status {
        OPEN("open"),
        PAID("paid"),
        SHIPPED("shipped"),
        CANCELLED("cancelled");

        private final String label;

        Status(String label) {
            this.label = label;
        }

        public String label() {
            return label;
        }
    }

    public static final class Order {
        private final String id;
        private final long cents;
        private Status status = Status.OPEN;

        public Order(String id, long cents) {
            if (cents < 0) {
                throw new IllegalArgumentException("negative amount: " + cents);
            }
            this.id = id;
            this.cents = cents;
        }

        public String id() { return id; }

        public long cents() { return cents; }

        public Status status() { return status; }

        @Override
        public boolean equals(Object other) {
            return other instanceof Order order && order.id.equals(id);
        }

        @Override
        public int hashCode() {
            return id.hashCode();
        }
    }

    public void subscribe(Listener listener) {
        synchronized (listeners) {
            listeners.add(Objects.requireNonNull(listener));
        }
    }

    public Order create(K key, String id, long cents) {
        ensureOpen();
        var order = new Order(id, cents);
        Order previous = orders.putIfAbsent(key, order);
        if (previous != null) {
            return previous;
        }
        publish(new Created(order, Instant.now()));
        return order;
    }

    public Optional<Order> find(K key) {
        return Optional.ofNullable(orders.get(key));
    }

    public List<Order> where(Predicate<? super Order> filter) {
        return orders.values().stream()
            .filter(filter)
            .sorted((a, b) -> Long.compare(b.cents(), a.cents()))
            .collect(Collectors.toList());
    }

    public long total(Status status) {
        long sum = 0;
        for (Order order : orders.values()) {
            if (order.status() == status) {
                sum += order.cents();
            }
        }
        return sum;
    }

    public String describe(Event event) {
        return switch (event) {
            case Created(Order order, Instant at) -> "created " + order.id() + " at " + at;
            case Cancelled(var order, var reason) when reason.isBlank() -> "cancelled " + order.id();
            case Cancelled c -> "cancelled " + c.order().id() + ": " + c.reason();
            case Shipped s -> {
                String took = s.took().toSeconds() + "s";
                yield "shipped " + s.order().id() + " with " + s.carrier() + " in " + took;
            }
        };
    }

    public boolean cancel(K key, String reason) {
        Order order = orders.get(key);
        if (order == null || order.status == Status.SHIPPED) {
            return false;
        }
        int attempt = 0;
        while (attempt++ < MAX_RETRIES) {
            try {
                order.status = Status.CANCELLED;
                publish(new Cancelled(order, reason));
                return true;
            } catch (RuntimeException e) {
                if (attempt == MAX_RETRIES) {
                    throw e;
                }
            }
        }
        return false;
    }

    private void publish(Event event) {
        List<Listener> snapshot;
        synchronized (listeners) {
            snapshot = List.copyOf(listeners);
        }
        snapshot.forEach(listener -> listener.on(event));
    }

    private void ensureOpen() {
        if (closed) {
            throw new IllegalStateException("closed after " + DEFAULT_TIMEOUT);
        }
    }

    @Override
    public void close() {
        closed = true;
        orders.clear();
    }
}
